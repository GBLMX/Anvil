package main

import (
	"context"
	"crypto/ed25519"
	"encoding/hex"
	"errors"
	"flag"
	"fmt"
	"log"
	"os"
	"os/signal"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"time"

	"github.com/GBLMX/Anvil/go/internal/fetch"
	"github.com/GBLMX/Anvil/go/internal/gateway"
	"github.com/GBLMX/Anvil/go/internal/pkg"
)

func main() {
	socket := flag.String("socket", "", "gateway Unix socket path")
	workspace := flag.String("workspace", "", "workspace root")
	allowRead := flag.Bool("allow-read", false, "grant sys.read_file")
	allowWrite := flag.Bool("allow-write", false, "grant sys.write_file")
	pluginID := flag.String("plugin-id", "plugin", "registered plugin id")
	tokenHash := flag.String("token-sha256", "", "hex SHA-256 of the 32-byte plugin token")
	workerTokenHash := flag.String("lsp-token-sha256", "", "hex SHA-256 of the file-worker token (legacy LSP flag)")
	lspControlTokenHash := flag.String("lsp-control-token-sha256", "", "hex SHA-256 of the restricted LSP control token (or set ANVIL_LSP_CONTROL_TOKEN_SHA256)")
	permissions := flag.String("permissions", "", "comma-separated granted permissions")
	execRunner := flag.String("exec-runner", "", "absolute anvil-exec-runner path")
	allowExec := flag.Bool("allow-exec", false, "grant sys.exec")
	noSandboxLSP := flag.Bool("no-sandbox-lsp", false, "run LSP tools without Landlock/seccomp")
	execTimeout := flag.Duration("exec-timeout", 5*time.Second, "default sys.exec timeout")
	maxOutput := flag.Int("max-output", 1<<20, "combined exec output limit")
	cgroupRoot := flag.String("cgroup-root", "", "delegated cgroup v2 root for per-session exec limits")
	allowFetch := flag.Bool("allow-fetch", false, "grant sys.fetch")
	fetchAllow := flag.String("fetch-allow", "", "comma-separated exact fetch hosts")
	fetchMax := flag.Int64("fetch-max", fetch.DefaultMaxBody, "maximum fetch body bytes")
	fetchTimeout := flag.Duration("fetch-timeout", 10*time.Second, "fetch timeout")
	installPlugin := flag.String("install-plugin", "", "verify and install one .anvil-plugin archive, then exit")
	installBundled := flag.String("install-bundled", "", "install official packages from a directory, then exit")
	pluginSignature := flag.String("plugin-signature", "", "detached Ed25519 signature file")
	pluginPublicKey := flag.String("plugin-public-key", "", "Ed25519 public key as hex or base64")
	pluginStore := flag.String("plugin-store", "", "content-addressed plugin store root")
	pluginSource := flag.String("plugin-source", "local-file", "installed source: local-file or official")
	role := flag.String("role", "editor", "gateway role: editor or installer")
	downloadWorkers := flag.Int("download-workers", 3, "maximum concurrent package downloads")
	downloadQueue := flag.Int("download-queue", 16, "maximum queued package downloads")
	pluginTrustStore := flag.String("plugin-trust-store", pkg.DefaultTrustStorePath(), "trusted Ed25519 key store")
	flag.Parse()

	store, storeErr := pkg.NewStore(*pluginStore)
	if storeErr != nil {
		fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", storeErr)
		os.Exit(2)
	}
	if *installBundled != "" {
		if *installPlugin != "" {
			fmt.Fprintln(os.Stderr, "anvil-gateway: -install-plugin and -install-bundled are mutually exclusive")
			os.Exit(2)
		}
		if err := installBundledPackages(store, *installBundled, *pluginTrustStore); err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: install bundled plugins: %v\n", err)
			os.Exit(1)
		}
		return
	}
	if *installPlugin != "" {
		if *pluginSignature == "" || *pluginPublicKey == "" {
			fmt.Fprintln(os.Stderr, "anvil-gateway: -install-plugin requires -plugin-signature and -plugin-public-key")
			os.Exit(2)
		}
		if *pluginSource != "official" && *pluginSource != "local-file" {
			fmt.Fprintln(os.Stderr, "anvil-gateway: -plugin-source must be official or local-file")
			os.Exit(2)
		}
		publicKey, err := pkg.DecodePublicKey(*pluginPublicKey)
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: public key: %v\n", err)
			os.Exit(2)
		}
		if err := pkg.AddTrustedKey(*pluginTrustStore, *pluginSource, publicKey); err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: trust plugin key: %v\n", err)
			os.Exit(2)
		}
		installed, err := store.InstallPackage(
			*installPlugin,
			*pluginSignature,
			publicKey,
			"",
			*pluginTrustStore,
			*pluginSource,
		)
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: install plugin: %v\n", err)
			os.Exit(2)
		}
		fmt.Printf("installed %s digest=%s\n", installed.Root, installed.Digest)
		return
	}
	if *socket == "" || *workspace == "" || *tokenHash == "" {
		fmt.Fprintln(os.Stderr, "anvil-gateway: -socket, -workspace, and -token-sha256 are required")
		os.Exit(2)
	}
	tokenHashValue, err := parseTokenHash(*tokenHash, "-token-sha256")
	if err != nil {
		fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", err)
		os.Exit(2)
	}
	var workerHash [32]byte
	if *workerTokenHash != "" {
		workerHash, err = parseTokenHash(*workerTokenHash, "-lsp-token-sha256")
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", err)
			os.Exit(2)
		}
	}
	controlToken := *lspControlTokenHash
	if controlToken == "" {
		controlToken = os.Getenv("ANVIL_LSP_CONTROL_TOKEN_SHA256")
	}
	var lspHash [32]byte
	if controlToken != "" {
		lspHash, err = parseTokenHash(controlToken, "LSP control token")
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", err)
			os.Exit(2)
		}
	}
	workspacePath, err := filepath.Abs(*workspace)
	if err != nil {
		fmt.Fprintf(os.Stderr, "anvil-gateway: workspace: %v\n", err)
		os.Exit(2)
	}
	var runnerPath string
	if *execRunner != "" {
		runnerPath, err = filepath.Abs(*execRunner)
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: exec runner: %v\n", err)
			os.Exit(2)
		}
	}
	if *allowExec && runnerPath == "" {
		fmt.Fprintln(os.Stderr, "anvil-gateway: -allow-exec requires -exec-runner")
		os.Exit(2)
	}
	granted := splitPermissions(*permissions)
	if *allowRead && !slices.Contains(granted, "fs.read:**") {
		granted = append(granted, "fs.read:**")
	}
	if *allowWrite && !slices.Contains(granted, "fs.write:**") {
		granted = append(granted, "fs.write:**")
	}
	if *allowExec && !slices.Contains(granted, "sys.exec") {
		granted = append(granted, "sys.exec")
	}
	var fetcher *fetch.Client
	if *allowFetch {
		hosts := splitPermissions(*fetchAllow)
		if len(hosts) == 0 {
			fmt.Fprintln(os.Stderr, "anvil-gateway: -allow-fetch requires -fetch-allow")
			os.Exit(2)
		}
		fetcher, err = fetch.New(fetch.Config{
			AllowedHosts: hosts,
			MaxBody:      *fetchMax,
			Timeout:      *fetchTimeout,
			Audit: func(name string) {
				log.Printf("sys.fetch sensitive header name=%s", name)
			},
		})
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: fetch: %v\n", err)
			os.Exit(2)
		}
		if !slices.Contains(granted, "sys.fetch") {
			granted = append(granted, "sys.fetch")
		}
	}
	var packageFetcher *fetch.Client
	if *allowFetch {
		hosts := splitPermissions(*fetchAllow)
		packageFetcher, err = fetch.New(fetch.Config{
			AllowedHosts: hosts,
			MaxBody:      pkg.MaxPackageBytes,
			Timeout:      *fetchTimeout,
		})
		if err != nil {
			fmt.Fprintf(os.Stderr, "anvil-gateway: package fetch: %v\n", err)
			os.Exit(2)
		}
	}
	server, err := gateway.Listen(gateway.Config{
		SocketPath:        *socket,
		Workspace:         workspacePath,
		PluginID:          *pluginID,
		Role:              *role,
		TokenSHA256:       tokenHashValue,
		WorkerTokenSHA256: workerHash,
		LSPTokenSHA256:    lspHash,
		Permissions:       granted,
		ExecRunner:        runnerPath,
		NoSandboxLSP:      *noSandboxLSP,
		ExecTimeout:       *execTimeout,
		MaxOutput:         *maxOutput,
		Fetcher:           fetcher,
		CgroupRoot:        *cgroupRoot,
		PackageFetcher:    packageFetcher,
		Store:             store,
		TrustStorePath:    *pluginTrustStore,
		DownloadWorkers:   *downloadWorkers,
		DownloadQueue:     *downloadQueue,
	})
	if err != nil {
		fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", err)
		os.Exit(2)
	}
	defer server.Close()
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	fmt.Fprintf(os.Stderr, "anvil-gateway: listening on %s\n", server.Addr())
	if err := server.Serve(ctx); err != nil {
		fmt.Fprintf(os.Stderr, "anvil-gateway: %v\n", err)
		os.Exit(2)
	}
}

func installBundledPackages(store *pkg.Store, directory, trustPath string) error {
	keySet, keySetErr := pkg.LoadOfficialKeySet(filepath.Join(directory, "official.keys.json"))
	if keySetErr != nil && !errors.Is(keySetErr, os.ErrNotExist) {
		return keySetErr
	}
	useKeySet := keySetErr == nil
	var legacyKey ed25519.PublicKey
	if useKeySet {
		for _, key := range keySet.Keys {
			publicKey, err := key.Ed25519()
			if err != nil {
				return fmt.Errorf("decode official key %q: %w", key.Name, err)
			}
			if err := pkg.AddTrustedKey(trustPath, "official:"+key.Name, publicKey); err != nil {
				return fmt.Errorf("trust official key %q: %w", key.Name, err)
			}
		}
	} else {
		keyData, err := os.ReadFile(filepath.Join(directory, "official.pub"))
		if err != nil {
			return fmt.Errorf("read official public key: %w", err)
		}
		legacyKey, err = pkg.DecodePublicKey(string(keyData))
		if err != nil {
			return fmt.Errorf("decode official public key: %w", err)
		}
		if err := pkg.AddTrustedKey(trustPath, "official", legacyKey); err != nil {
			return fmt.Errorf("trust official key: %w", err)
		}
	}
	entries, err := os.ReadDir(directory)
	if err != nil {
		return fmt.Errorf("read package directory: %w", err)
	}
	installed := 0
	for _, entry := range entries {
		if entry.IsDir() || !strings.HasSuffix(entry.Name(), ".anvil-plugin") {
			continue
		}
		archivePath := filepath.Join(directory, entry.Name())
		signaturePath := archivePath + ".sig"
		if _, err := os.Stat(signaturePath); err != nil {
			return fmt.Errorf("signature for %s: %w", entry.Name(), err)
		}
		var result pkg.ManagedPlugin
		if useKeySet {
			result, err = pkg.InstallOfficialPackage(store, archivePath, signaturePath, keySet, trustPath, "official")
		} else {
			result, err = store.InstallPackage(archivePath, signaturePath, legacyKey, "", trustPath, "official")
		}
		if err != nil {
			return fmt.Errorf("install %s: %w", entry.Name(), err)
		}
		fmt.Printf("installed %s version=%s digest=%s\n", result.ID, result.Version, result.Digest)
		installed++
	}
	if installed == 0 {
		return fmt.Errorf("no .anvil-plugin packages in %s", directory)
	}
	return nil
}

func splitPermissions(value string) []string {
	if value == "" {
		return nil
	}
	var permissions []string
	for permission := range strings.SplitSeq(value, ",") {
		if permission = strings.TrimSpace(permission); permission != "" {
			permissions = append(permissions, permission)
		}
	}
	return permissions
}

func parseTokenHash(value, label string) ([32]byte, error) {
	decoded, err := hex.DecodeString(value)
	if err != nil || len(decoded) != 32 {
		return [32]byte{}, fmt.Errorf("%s must be 64 hex characters", label)
	}
	var hash [32]byte
	copy(hash[:], decoded)
	if hash == ([32]byte{}) {
		return [32]byte{}, fmt.Errorf("%s must not be all zeros", label)
	}
	return hash, nil
}
