/*
 * libperox_exec.so: lets PeroxIDE's toolchain run on Android when the app targets a
 * current Android version.
 *
 * Since Android 10, an app that targets API 29 or later can't exec() a file in its own
 * data folder (W^X), and PeroxIDE's toolchain (cargo, rustc, perox-ld, clang) and
 * everything a build makes (build scripts, tests, console programs) live there. Mapping
 * such a file as code is still allowed: the system linker can load an ELF program from
 * there (`/system/bin/linker64 PROGRAM ARGS...`), and dlopen() loads proc macros.
 *
 * PeroxIDE sets LD_PRELOAD to this library for everything it starts. Each exec/spawn is
 * tried as it is first; only when Android refuses it (EACCES):
 *   - an ELF program is started as `linker64 PROGRAM ARGS...`, and
 *   - a script (`#!INTERPRETER [ARG]`) as `INTERPRETER [ARG] SCRIPT ARGS...` (the
 *     interpreter itself going through the same rules).
 * A program started through the linker sees the linker as /proc/self/exe; the program's
 * own path goes in PEROX_EXEC_SELF, and readlink("/proc/self/exe") answers with it (Rust's
 * current_exe(), LLVM's getMainExecutable()).
 *
 * Exec runs in a forked child, where only async-signal-safe calls are allowed: no malloc
 * here, only the stack. The real functions are looked up when the library loads.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <spawn.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define LINKER "/system/bin/linker64"
#define SELF "PEROX_EXEC_SELF"
#define MAX_DEPTH 4

extern char **environ;

typedef int (*execve_fn)(const char *, char *const[], char *const[]);
typedef int (*spawn_fn)(pid_t *, const char *, const posix_spawn_file_actions_t *,
                        const posix_spawnattr_t *, char *const[], char *const[]);
typedef ssize_t (*readlink_fn)(const char *, char *, size_t);
typedef ssize_t (*readlinkat_fn)(int, const char *, char *, size_t);

static execve_fn real_execve;
static spawn_fn real_spawn;
static readlink_fn real_readlink;
static readlinkat_fn real_readlinkat;

__attribute__((constructor)) static void init(void) {
    real_execve = (execve_fn)dlsym(RTLD_NEXT, "execve");
    real_spawn = (spawn_fn)dlsym(RTLD_NEXT, "posix_spawn");
    real_readlink = (readlink_fn)dlsym(RTLD_NEXT, "readlink");
    real_readlinkat = (readlinkat_fn)dlsym(RTLD_NEXT, "readlinkat");
}

/* ---- what a file is ------------------------------------------------------------- */

enum kind { OTHER, ELF, SCRIPT };

/* Reads the file's first line: ELF, or `#!` with its interpreter and optional argument
 * (into interp/arg, which point into line). */
static enum kind kind_of(const char *path, char *line, size_t size, char **interp, char **arg) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return OTHER;
    ssize_t n = read(fd, line, size - 1);
    close(fd);
    if (n < 4) return OTHER;
    line[n] = 0;
    if (line[0] == 0x7f && line[1] == 'E' && line[2] == 'L' && line[3] == 'F') return ELF;
    if (line[0] != '#' || line[1] != '!') return OTHER;
    char *p = line + 2, *end = line + n;
    for (char *q = p; q < end; q++)
        if (*q == '\n') { *q = 0; end = q; break; }
    while (*p == ' ' || *p == '\t') p++;
    if (!*p) return OTHER;
    *interp = p;
    while (*p && *p != ' ' && *p != '\t') p++;
    *arg = NULL;
    if (*p) {
        *p++ = 0;
        while (*p == ' ' || *p == '\t') p++;
        /* Linux passes the rest of the line as one argument, trailing blanks dropped. */
        char *e = p + strlen(p);
        while (e > p && (e[-1] == ' ' || e[-1] == '\t' || e[-1] == '\r')) *--e = 0;
        if (*p) *arg = p;
    }
    return SCRIPT;
}

static size_t count(char *const v[]) {
    size_t n = 0;
    if (v) while (v[n]) n++;
    return n;
}

/* PATH as given, or made absolute against the working folder (into buf). */
static const char *absolute(const char *path, char *buf, size_t size) {
    if (path[0] == '/') return path;
    if (!getcwd(buf, size)) return path;
    size_t l = strlen(buf);
    if (l + 1 + strlen(path) + 1 > size) return path;
    buf[l] = '/';
    strcpy(buf + l + 1, path);
    return buf;
}

/* envp with PEROX_EXEC_SELF=self (replacing one it has) into out, which has room for
 * count(envp) + 2 entries. */
static void with_self(char *const envp[], const char *self_entry, char **out) {
    size_t j = 0, n = count(envp), l = strlen(SELF);
    for (size_t i = 0; i < n; i++)
        if (!(strncmp(envp[i], SELF, l) == 0 && envp[i][l] == '='))
            out[j++] = envp[i];
    out[j++] = (char *)self_entry;
    out[j] = NULL;
}

/* ---- exec ----------------------------------------------------------------------- */

static int run(const char *path, char *const argv[], char *const envp[], int depth);

/* `path` was refused: start it the way Android allows. */
static int fallback(const char *path, char *const argv[], char *const envp[], int depth) {
    char line[256], cwd[PATH_MAX], *interp, *arg;
    enum kind k = kind_of(path, line, sizeof line, &interp, &arg);
    size_t argc = count(argv);
    if (k == ELF) {
        const char *self = absolute(path, cwd, sizeof cwd);
        char self_entry[PATH_MAX + sizeof SELF + 1];
        size_t l = strlen(SELF);
        if (strlen(self) + l + 2 > sizeof self_entry) { errno = ENAMETOOLONG; return -1; }
        memcpy(self_entry, SELF, l);
        self_entry[l] = '=';
        strcpy(self_entry + l + 1, self);
        char *nargv[argc + 3];
        nargv[0] = (char *)LINKER;
        nargv[1] = (char *)self;
        size_t j = 2;
        for (size_t i = 1; i < argc; i++) nargv[j++] = argv[i];
        nargv[j] = NULL;
        char *nenv[count(envp) + 2];
        with_self(envp, self_entry, nenv);
        return real_execve(LINKER, nargv, nenv);
    }
    if (k == SCRIPT && depth < MAX_DEPTH) {
        char *nargv[argc + 4];
        size_t j = 0;
        nargv[j++] = interp;
        if (arg) nargv[j++] = arg;
        nargv[j++] = (char *)path;
        for (size_t i = 1; i < argc; i++) nargv[j++] = argv[i];
        nargv[j] = NULL;
        return run(interp, nargv, envp, depth + 1);
    }
    errno = EACCES;
    return -1;
}

static int run(const char *path, char *const argv[], char *const envp[], int depth) {
    int r = real_execve(path, argv, envp);
    if (errno != EACCES) return r;
    return fallback(path, argv, envp, depth);
}

/* execvp's search of PATH, each candidate through run(). */
static int run_p(const char *file, char *const argv[], char *const envp[]) {
    if (!*file) { errno = ENOENT; return -1; }
    if (strchr(file, '/')) return run(file, argv, envp, 0);
    const char *path = getenv("PATH");
    if (!path || !*path) path = "/system/bin:/system/xbin";
    size_t fl = strlen(file);
    int saw_eacces = 0;
    for (const char *p = path;; ) {
        const char *colon = strchr(p, ':');
        size_t dl = colon ? (size_t)(colon - p) : strlen(p);
        char buf[PATH_MAX];
        if (dl + 1 + fl + 1 <= sizeof buf) {
            memcpy(buf, p, dl);
            size_t at = dl;
            if (dl) buf[at++] = '/';
            memcpy(buf + at, file, fl + 1);
            run(buf, argv, envp, 0);
            if (errno == EACCES) saw_eacces = 1;
            else if (errno != ENOENT && errno != ENOTDIR) return -1;
        }
        if (!colon) break;
        p = colon + 1;
    }
    if (saw_eacces) errno = EACCES;
    return -1;
}

int execve(const char *path, char *const argv[], char *const envp[]) {
    return run(path, argv, envp, 0);
}

int execv(const char *path, char *const argv[]) {
    return run(path, argv, environ, 0);
}

int execvp(const char *file, char *const argv[]) {
    return run_p(file, argv, environ);
}

int execvpe(const char *file, char *const argv[], char *const envp[]) {
    return run_p(file, argv, envp);
}

/* execl/execle/execlp gather their arguments and come here (bionic's own versions call
 * execve inside libc, where LD_PRELOAD can't reach). */
#define GATHER(first)                                         \
    va_list ap;                                               \
    size_t n = 1;                                             \
    va_start(ap, first);                                      \
    while (va_arg(ap, char *)) n++;                           \
    va_end(ap);                                               \
    char *argv[n + 1];                                        \
    argv[0] = (char *)first;                                  \
    va_start(ap, first);                                      \
    for (size_t i = 1; i <= n; i++) argv[i] = va_arg(ap, char *);

int execl(const char *path, const char *arg0, ...) {
    GATHER(arg0)
    va_end(ap);
    return run(path, argv, environ, 0);
}

int execlp(const char *file, const char *arg0, ...) {
    GATHER(arg0)
    va_end(ap);
    return run_p(file, argv, environ);
}

int execle(const char *path, const char *arg0, ...) {
    GATHER(arg0)
    char *const *envp = va_arg(ap, char *const *);
    va_end(ap);
    return run(path, argv, envp, 0);
}

/* ---- posix_spawn ---------------------------------------------------------------- */

static int spawn(pid_t *pid, const char *path, const posix_spawn_file_actions_t *fa,
                 const posix_spawnattr_t *attr, char *const argv[], char *const envp[],
                 int depth) {
    int r = real_spawn(pid, path, fa, attr, argv, envp);
    if (r != EACCES) return r;
    char line[256], cwd[PATH_MAX], *interp, *arg;
    enum kind k = kind_of(path, line, sizeof line, &interp, &arg);
    size_t argc = count(argv);
    if (k == ELF) {
        const char *self = absolute(path, cwd, sizeof cwd);
        char self_entry[PATH_MAX + sizeof SELF + 1];
        size_t l = strlen(SELF);
        if (strlen(self) + l + 2 > sizeof self_entry) return ENAMETOOLONG;
        memcpy(self_entry, SELF, l);
        self_entry[l] = '=';
        strcpy(self_entry + l + 1, self);
        char *nargv[argc + 3];
        nargv[0] = (char *)LINKER;
        nargv[1] = (char *)self;
        size_t j = 2;
        for (size_t i = 1; i < argc; i++) nargv[j++] = argv[i];
        nargv[j] = NULL;
        char *nenv[count(envp) + 2];
        with_self(envp, self_entry, nenv);
        return real_spawn(pid, LINKER, fa, attr, nargv, nenv);
    }
    if (k == SCRIPT && depth < MAX_DEPTH) {
        char *nargv[argc + 4];
        size_t j = 0;
        nargv[j++] = interp;
        if (arg) nargv[j++] = arg;
        nargv[j++] = (char *)path;
        for (size_t i = 1; i < argc; i++) nargv[j++] = argv[i];
        nargv[j] = NULL;
        return spawn(pid, interp, fa, attr, nargv, envp, depth + 1);
    }
    return r;
}

int posix_spawn(pid_t *pid, const char *path, const posix_spawn_file_actions_t *fa,
                const posix_spawnattr_t *attr, char *const argv[], char *const envp[]) {
    return spawn(pid, path, fa, attr, argv, envp, 0);
}

int posix_spawnp(pid_t *pid, const char *file, const posix_spawn_file_actions_t *fa,
                 const posix_spawnattr_t *attr, char *const argv[], char *const envp[]) {
    if (strchr(file, '/')) return spawn(pid, file, fa, attr, argv, envp, 0);
    const char *path = getenv("PATH");
    if (!path || !*path) path = "/system/bin:/system/xbin";
    size_t fl = strlen(file);
    int last = ENOENT;
    for (const char *p = path;; ) {
        const char *colon = strchr(p, ':');
        size_t dl = colon ? (size_t)(colon - p) : strlen(p);
        char buf[PATH_MAX];
        if (dl + 1 + fl + 1 <= sizeof buf) {
            memcpy(buf, p, dl);
            size_t at = dl;
            if (dl) buf[at++] = '/';
            memcpy(buf + at, file, fl + 1);
            if (access(buf, F_OK) == 0) {
                int r = spawn(pid, buf, fa, attr, argv, envp, 0);
                if (r == 0) return 0;
                last = r;
                if (r != EACCES && r != ENOENT && r != ENOTDIR) return r;
            }
        }
        if (!colon) break;
        p = colon + 1;
    }
    return last;
}

/* ---- /proc/self/exe ------------------------------------------------------------- */

/* For a program started through the linker: its own path instead of the linker's. */
static ssize_t self_exe(char *buf, size_t size, ssize_t n) {
    if (n <= 0) return n;
    static const char tail[] = "/linker64";
    size_t tl = sizeof tail - 1;
    if ((size_t)n < tl || memcmp(buf + n - tl, tail, tl) != 0) return n;
    const char *self = getenv(SELF);
    if (!self || !*self) return n;
    size_t l = strlen(self);
    if (l > size) l = size;
    memcpy(buf, self, l);
    return (ssize_t)l;
}

ssize_t readlink(const char *path, char *buf, size_t size) {
    ssize_t n = real_readlink(path, buf, size);
    if (strcmp(path, "/proc/self/exe") == 0) return self_exe(buf, size, n);
    return n;
}

ssize_t readlinkat(int dirfd, const char *path, char *buf, size_t size) {
    ssize_t n = real_readlinkat(dirfd, path, buf, size);
    if (strcmp(path, "/proc/self/exe") == 0) return self_exe(buf, size, n);
    return n;
}
