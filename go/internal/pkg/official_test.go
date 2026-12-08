package pkg

import (
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"testing"
)

func testKeySet(t *testing.T, dir string, keys ...ed25519.PublicKey) *OfficialKeySet {
	t.Helper()
	if err := os.MkdirAll(dir, 0o700); err != nil {
		t.Fatalf("mkdir key set: %v", err)
	}
	payload := OfficialKeySet{Version: 1}
	for index, public := range keys {
		payload.Keys = append(payload.Keys, OfficialKey{
			Name:      fmt.Sprintf("key%d", index),
			KeyID:     PublisherKeyID(public),
			PublicKey: hex.EncodeToString(public),
		})
	}
	data, err := json.Marshal(payload)
	if err != nil {
		t.Fatalf("marshal key set: %v", err)
	}
	path := filepath.Join(dir, "official.keys.json")
	writeFile(t, path, data)
	set, err := LoadOfficialKeySet(path)
	if err != nil {
		t.Fatalf("load key set: %v", err)
	}
	return set
}

func testStore(t *testing.T, dir string) *Store {
	t.Helper()
	store, err := NewStore(filepath.Join(dir, "plugins"))
	if err != nil {
		t.Fatalf("new store: %v", err)
	}
	t.Cleanup(func() {
		_ = filepath.WalkDir(store.Root, func(path string, entry os.DirEntry, walkErr error) error {
			if walkErr == nil {
				_ = os.Chmod(path, 0o700)
			}
			return nil
		})
		_ = os.RemoveAll(store.Root)
	})
	return store
}

func signedPackageWithKey(t *testing.T, dir string, private ed25519.PrivateKey) (archive, signature string) {
	t.Helper()
	data := archiveBytes(t, []entry{
		{name: "plugin.json", data: `{"id":"demo","version":"1.0.0","entry":"main.luau"}`},
		{name: "main.luau", data: "return 1"},
	})
	archive = filepath.Join(dir, "demo.anvil-plugin")
	signature = archive + ".sig"
	writeFile(t, archive, data)
	digest := sha256.Sum256(data)
	writeFile(t, signature, ed25519.Sign(private, digest[:]))
	return archive, signature
}

func TestInstallOfficialPackageKeyMatrix(t *testing.T) {
	primaryPublic, primaryPrivate, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("primary key: %v", err)
	}
	backupPublic, backupPrivate, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("backup key: %v", err)
	}
	outsidePublic, outsidePrivate, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("outside key: %v", err)
	}
	root := t.TempDir()
	keySet := testKeySet(t, root, primaryPublic, backupPublic)
	outsideSet := testKeySet(t, filepath.Join(root, "outside"), primaryPublic, backupPublic, outsidePublic)

	cases := []struct {
		name    string
		set     *OfficialKeySet
		private ed25519.PrivateKey
		public  ed25519.PublicKey
		trusted []ed25519.PublicKey
		wantErr error
	}{
		{
			name:    "primary signature with primary trusted",
			set:     keySet,
			private: primaryPrivate,
			public:  primaryPublic,
			trusted: []ed25519.PublicKey{primaryPublic},
		},
		{
			name:    "backup signature with backup trusted",
			set:     keySet,
			private: backupPrivate,
			public:  backupPublic,
			trusted: []ed25519.PublicKey{backupPublic},
		},
		{
			name:    "backup signature with only primary trusted",
			set:     keySet,
			private: backupPrivate,
			public:  backupPublic,
			trusted: []ed25519.PublicKey{primaryPublic},
			wantErr: ErrUntrustedKey,
		},
		{
			name:    "primary signature with only backup trusted",
			set:     keySet,
			private: primaryPrivate,
			public:  primaryPublic,
			trusted: []ed25519.PublicKey{backupPublic},
			wantErr: ErrUntrustedKey,
		},
		{
			name:    "outside signature not in trust store",
			set:     outsideSet,
			private: outsidePrivate,
			public:  outsidePublic,
			trusted: []ed25519.PublicKey{primaryPublic, backupPublic},
			wantErr: ErrUntrustedKey,
		},
		{
			name:    "overlap primary signature",
			set:     keySet,
			private: primaryPrivate,
			public:  primaryPublic,
			trusted: []ed25519.PublicKey{primaryPublic, backupPublic},
		},
		{
			name:    "overlap backup signature",
			set:     keySet,
			private: backupPrivate,
			public:  backupPublic,
			trusted: []ed25519.PublicKey{primaryPublic, backupPublic},
		},
	}

	for _, test := range cases {
		t.Run(test.name, func(t *testing.T) {
			dir := t.TempDir()
			archive, signature := signedPackageWithKey(t, dir, test.private)
			writeFile(t, signature+".key", []byte(PublisherKeyID(test.public)+"\n"))
			trustPath := filepath.Join(dir, "trust.json")
			for _, public := range test.trusted {
				if err := AddTrustedKey(trustPath, "test", public); err != nil {
					t.Fatalf("trust key: %v", err)
				}
			}
			store := testStore(t, dir)
			_, err := InstallOfficialPackage(store, archive, signature, test.set, trustPath, "official")
			if test.wantErr == nil {
				if err != nil {
					t.Fatalf("install: %v", err)
				}
				return
			}
			if !errors.Is(err, test.wantErr) {
				t.Fatalf("install error = %v, want %v", err, test.wantErr)
			}
		})
	}
}

func TestInstallOfficialPackageRejectsUnknownKeyID(t *testing.T) {
	public, private, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("key: %v", err)
	}
	dir := t.TempDir()
	archive, signature := signedPackageWithKey(t, dir, private)
	writeFile(t, signature+".key", []byte("sha256:"+fmt.Sprintf("%064x", 1)+"\n"))
	trustPath := filepath.Join(dir, "trust.json")
	if err := AddTrustedKey(trustPath, "test", public); err != nil {
		t.Fatalf("trust key: %v", err)
	}
	set := testKeySet(t, dir, public)
	store := testStore(t, dir)
	if _, err := InstallOfficialPackage(store, archive, signature, set, trustPath, "official"); !errors.Is(err, ErrUnknownSigningKey) {
		t.Fatalf("install error = %v, want %v", err, ErrUnknownSigningKey)
	}
}

func TestInstallOfficialPackageRequiresKeyID(t *testing.T) {
	public, private, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("key: %v", err)
	}
	dir := t.TempDir()
	archive, signature := signedPackageWithKey(t, dir, private)
	trustPath := filepath.Join(dir, "trust.json")
	if err := AddTrustedKey(trustPath, "test", public); err != nil {
		t.Fatalf("trust key: %v", err)
	}
	set := testKeySet(t, dir, public)
	store := testStore(t, dir)
	if _, err := InstallOfficialPackage(store, archive, signature, set, trustPath, "official"); err == nil {
		t.Fatal("install without a signing key id was accepted")
	}
}

func TestLoadOfficialKeySetValidation(t *testing.T) {
	first, _, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("first key: %v", err)
	}
	second, _, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatalf("second key: %v", err)
	}
	firstHex := hex.EncodeToString(first)
	secondHex := hex.EncodeToString(second)
	firstID := PublisherKeyID(first)
	secondID := PublisherKeyID(second)

	tests := []struct {
		name string
		body string
	}{
		{
			name: "wrong version",
			body: fmt.Sprintf(`{"version":2,"keys":[{"name":"a","key_id":%q,"public_key":%q}]}`, firstID, firstHex),
		},
		{
			name: "empty",
			body: `{"version":1,"keys":[]}`,
		},
		{
			name: "mismatched id",
			body: fmt.Sprintf(`{"version":1,"keys":[{"name":"a","key_id":%q,"public_key":%q}]}`, secondID, firstHex),
		},
		{
			name: "duplicate key",
			body: fmt.Sprintf(`{"version":1,"keys":[{"name":"a","key_id":%q,"public_key":%q},{"name":"b","key_id":%q,"public_key":%q}]}`, firstID, firstHex, firstID, firstHex),
		},
		{
			name: "short key",
			body: fmt.Sprintf(`{"version":1,"keys":[{"name":"a","key_id":%q,"public_key":"%s"}]}`, firstID, firstHex[:32]),
		},
		{
			name: "bad hex",
			body: fmt.Sprintf(`{"version":1,"keys":[{"name":"a","key_id":%q,"public_key":"zz"}]}`, firstID),
		},
		{
			name: "valid",
			body: fmt.Sprintf(`{"version":1,"keys":[{"name":"a","key_id":%q,"public_key":%q},{"name":"b","key_id":%q,"public_key":%q}]}`, firstID, firstHex, secondID, secondHex),
		},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "official.keys.json")
			writeFile(t, path, []byte(test.body))
			set, err := LoadOfficialKeySet(path)
			if test.name == "valid" {
				if err != nil {
					t.Fatalf("load: %v", err)
				}
				if len(set.Keys) != 2 {
					t.Fatalf("keys = %d, want 2", len(set.Keys))
				}
				return
			}
			if err == nil {
				t.Fatal("invalid key set was accepted")
			}
		})
	}
}

func TestReadSigningKeyID(t *testing.T) {
	valid := "sha256:" + fmt.Sprintf("%064x", 42)
	tests := []struct {
		name  string
		value string
		want  string
		ok    bool
	}{
		{name: "valid", value: valid + "\n", want: valid, ok: true},
		{name: "uppercase", value: "SHA256:" + fmt.Sprintf("%064X", 42), want: valid, ok: true},
		{name: "missing prefix", value: fmt.Sprintf("%064x", 42), ok: false},
		{name: "short", value: "sha256:1234", ok: false},
		{name: "not hex", value: "sha256:" + string(make([]byte, 64)), ok: false},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "demo.anvil-plugin.sig.key")
			writeFile(t, path, []byte(test.value))
			got, err := ReadSigningKeyID(path)
			if !test.ok {
				if err == nil {
					t.Fatalf("accepted invalid key id %q", test.value)
				}
				return
			}
			if err != nil {
				t.Fatalf("read: %v", err)
			}
			if got != test.want {
				t.Fatalf("got %q, want %q", got, test.want)
			}
		})
	}
}
