package gateway

import (
	"strconv"
	"sync"
	"time"

	"github.com/GBLMX/Anvil/go/internal/execrunner"
)

const userTaskCacheTTL = 100 * time.Millisecond

var userTaskCountCache struct {
	mu    sync.Mutex
	at    time.Time
	count uint64
}

func cachedUserTaskCount() uint64 {
	userTaskCountCache.mu.Lock()
	defer userTaskCountCache.mu.Unlock()
	if !userTaskCountCache.at.IsZero() && time.Since(userTaskCountCache.at) < userTaskCacheTTL {
		return userTaskCountCache.count
	}
	count, err := execrunner.UserTaskCount()
	if err != nil {
		return 0
	}
	userTaskCountCache.at = time.Now()
	userTaskCountCache.count = count
	return count
}

func userTaskCountEnv() string {
	count := cachedUserTaskCount()
	if count == 0 {
		return ""
	}
	return "ANVIL_USER_TASK_COUNT=" + strconv.FormatUint(count, 10)
}
