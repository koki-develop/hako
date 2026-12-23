// Says whose permissions a process is judged by, and starts another one with
// or without handing its own on. usage: probe report | plain <x> … | disclaim <x> …
#include <ApplicationServices/ApplicationServices.h>
#include <dlfcn.h>
#include <spawn.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
extern char **environ;
int main(int argc, char **argv) {
  if (argc < 2) return 2;
  if (!strcmp(argv[1], "report")) {
    pid_t (*of)(pid_t) = (pid_t (*)(pid_t))dlsym(RTLD_DEFAULT, "responsibility_get_pid_responsible_for_pid");
    printf("pid=%d responsible=%d accessibility=%d post=%d listen=%d screen=%d\n", getpid(), of ? of(getpid()) : -1,
           AXIsProcessTrusted(), CGPreflightPostEventAccess(), CGPreflightListenEventAccess(), CGPreflightScreenCaptureAccess());
    return 0;
  }
  // Has macOS ask the user, under the name of whose permission it is.
  if (!strcmp(argv[1], "ask")) {
    const void *k[] = {kAXTrustedCheckOptionPrompt}, *v[] = {kCFBooleanTrue};
    CFDictionaryRef options = CFDictionaryCreate(NULL, k, v, 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    printf("trusted=%d\n", AXIsProcessTrustedWithOptions(options));
    fflush(stdout);
    sleep(6);
    return 0;
  }
  if (argc < 3) return 2;
  posix_spawnattr_t attr;
  posix_spawnattr_init(&attr);
  if (!strcmp(argv[1], "disclaim")) {
    int (*set)(posix_spawnattr_t *, int) = (int (*)(posix_spawnattr_t *, int))dlsym(RTLD_DEFAULT, "responsibility_spawnattrs_setdisclaim");
    if (!set) { puts("FAIL no responsibility_spawnattrs_setdisclaim"); return 3; }
    int e = set(&attr, 1);
    if (e) { printf("FAIL disclaim %d\n", e); return 3; }
  }
  pid_t pid;
  int e = posix_spawn(&pid, argv[2], NULL, &attr, argv + 2, environ);
  if (e) { printf("FAIL spawn %s: %s\n", argv[2], strerror(e)); return 3; }
  int status;
  waitpid(pid, &status, 0);
  return WIFEXITED(status) ? WEXITSTATUS(status) : 4;
}
