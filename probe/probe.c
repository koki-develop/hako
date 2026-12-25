// Starts another process with or without handing its own permissions on, and
// asks macOS for a permission as a command of a Bot would.
// usage: probe report | tcc <service> | plain <x> … | disclaim <x> … | become <x> …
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
  setbuf(stdout, NULL);
  if (!strcmp(argv[1], "report")) {
    pid_t (*of)(pid_t) = (pid_t (*)(pid_t))dlsym(RTLD_DEFAULT, "responsibility_get_pid_responsible_for_pid");
    printf("pid=%d responsible=%d accessibility=%d post=%d\n", getpid(), of ? of(getpid()) : -1, AXIsProcessTrusted(), CGPreflightPostEventAccess());
    return 0;
  }
  if (argc < 3) return 2;
  // Folders are never asked about on a Mac without SIP, so the question that
  // macOS would ask is asked for by its name.
  if (!strcmp(argv[1], "tcc")) {
    void *lib = dlopen("/System/Library/PrivateFrameworks/TCC.framework/TCC", RTLD_NOW);
    int (*preflight)(CFStringRef, CFDictionaryRef) = lib ? dlsym(lib, "TCCAccessPreflight") : NULL;
    void (*request)(CFStringRef, CFDictionaryRef, void (^)(bool)) = lib ? dlsym(lib, "TCCAccessRequest") : NULL;
    if (!preflight || !request) { puts("no TCC"); return 3; }
    CFStringRef service = CFStringCreateWithCString(NULL, argv[2], kCFStringEncodingUTF8);
    printf("preflight=%d (0 allowed, 1 denied, 2 not known) ", preflight(service, NULL));
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block bool allowed = false;
    request(service, NULL, ^(bool yes) { allowed = yes; dispatch_semaphore_signal(done); });
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 20 * NSEC_PER_SEC))) { puts("no answer"); return 4; }
    printf("allowed=%d\n", allowed);
    return 0;
  }
  posix_spawnattr_t attr;
  posix_spawnattr_init(&attr);
  // Becomes the other one, with the same process number.
  if (!strcmp(argv[1], "become")) posix_spawnattr_setflags(&attr, POSIX_SPAWN_SETEXEC);
  if (strcmp(argv[1], "plain")) {
    int (*set)(posix_spawnattr_t *, int) = (int (*)(posix_spawnattr_t *, int))dlsym(RTLD_DEFAULT, "responsibility_spawnattrs_setdisclaim");
    if (!set || set(&attr, 1)) { puts("FAIL disclaim"); return 3; }
  }
  pid_t pid;
  int e = posix_spawn(&pid, argv[2], NULL, &attr, argv + 2, environ);
  if (e) { printf("FAIL spawn %s: %s\n", argv[2], strerror(e)); return 3; }
  int status;
  waitpid(pid, &status, 0);
  return WIFEXITED(status) ? WEXITSTATUS(status) : 4;
}
