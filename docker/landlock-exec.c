// Stormo per-agent sandbox launcher.
//
// Applies a Landlock filesystem allow-list and a small seccomp filter, then
// execs the real executable (Pi). It runs inside the existing roost container
// and needs no extra privileges: Landlock only requires PR_SET_NO_NEW_PRIVS.
//
// Environment (all paths are inside the roost container):
//   STORMO_SANDBOX_ROOT        writable workspace root (the isolation boundary)
//   STORMO_SANDBOX_AGENT_DIR   writable per-agent Pi state dir
//   STORMO_SANDBOX_SKILL_DIR   read-only per-agent skill dir (optional)
//   STORMO_SANDBOX_SKILL_EXEC  "1" allows executing files in the skill dir
//   STORMO_SANDBOX_UPLOAD_DIR  read-only chat upload dir (optional)
//   STORMO_SANDBOX_VERBOSE     "1" prints the applied rules to stderr
//   STORMO_SANDBOX             "0" disables the sandbox (handled by wrapper)

#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/landlock.h>
#include <linux/seccomp.h>
#include <sched.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/vfs.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef __NR_landlock_create_ruleset
#define __NR_landlock_create_ruleset 444
#endif
#ifndef __NR_landlock_add_rule
#define __NR_landlock_add_rule 445
#endif
#ifndef __NR_landlock_restrict_self
#define __NR_landlock_restrict_self 446
#endif

#ifndef LANDLOCK_ACCESS_FS_REFER
#define LANDLOCK_ACCESS_FS_REFER (1ULL << 13)
#endif
#ifndef LANDLOCK_ACCESS_FS_TRUNCATE
#define LANDLOCK_ACCESS_FS_TRUNCATE (1ULL << 14)
#endif
#ifndef LANDLOCK_CREATE_RULESET_VERSION
#define LANDLOCK_CREATE_RULESET_VERSION (1U << 0)
#endif
#ifndef FUSE_SUPER_MAGIC
#define FUSE_SUPER_MAGIC 0x65735546
#endif
#ifndef V9FS_MAGIC
#define V9FS_MAGIC 0x01021997
#endif
// Observed on Docker Desktop for macOS shared bind mounts.
#ifndef STORMO_MACOS_SHARED_FS_MAGIC
#define STORMO_MACOS_SHARED_FS_MAGIC 0x6a656a63UL
#endif

#define BASE_FS_RIGHTS                                                     \
    (LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_WRITE_FILE |          \
     LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_READ_DIR |          \
     LANDLOCK_ACCESS_FS_REMOVE_DIR | LANDLOCK_ACCESS_FS_REMOVE_FILE |      \
     LANDLOCK_ACCESS_FS_MAKE_CHAR | LANDLOCK_ACCESS_FS_MAKE_DIR |          \
     LANDLOCK_ACCESS_FS_MAKE_REG | LANDLOCK_ACCESS_FS_MAKE_SOCK |          \
     LANDLOCK_ACCESS_FS_MAKE_FIFO | LANDLOCK_ACCESS_FS_MAKE_BLOCK |        \
     LANDLOCK_ACCESS_FS_MAKE_SYM)

#define READ_EXEC_RIGHTS                                                   \
    (LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_READ_DIR |          \
     LANDLOCK_ACCESS_FS_EXECUTE)

#define READ_ONLY_FILE_RIGHTS (LANDLOCK_ACCESS_FS_READ_FILE)

#define WRITE_DIR_RIGHTS                                                   \
    (LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_WRITE_FILE |        \
     LANDLOCK_ACCESS_FS_READ_DIR | LANDLOCK_ACCESS_FS_REMOVE_DIR |          \
     LANDLOCK_ACCESS_FS_REMOVE_FILE | LANDLOCK_ACCESS_FS_MAKE_DIR |         \
     LANDLOCK_ACCESS_FS_MAKE_REG | LANDLOCK_ACCESS_FS_MAKE_SOCK |           \
     LANDLOCK_ACCESS_FS_MAKE_FIFO | LANDLOCK_ACCESS_FS_MAKE_SYM)

#define DEV_RIGHTS                                                          \
    (LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_WRITE_FILE)

#define STORMO_SANDBOX_VERSION "10"

// Build-time flag: Landlock is enabled by default; build with
// STORMO_LANDLOCK_ENABLED=0 to disable Landlock everywhere (seccomp still
// runs). At runtime STORMO_SANDBOX_LANDLOCK=1 forces it on and =0 forces it off.
#ifndef STORMO_LANDLOCK_ENABLED
#define STORMO_LANDLOCK_ENABLED 1
#endif

// Build-time flag: when 1 (default), automatically disable Landlock on macOS
// Docker Desktop shared filesystems (FUSE/virtiofs/9p) or when the workspace
// preflight fails, keeping the seccomp filter. Build with 0 to strictly
// enforce Landlock everywhere. Only applies when Landlock is enabled.
#ifndef STORMO_LANDLOCK_AUTO_DISABLE
#define STORMO_LANDLOCK_AUTO_DISABLE 1
#endif

static int verbose = 0;
static FILE *diag_file = NULL;

static void log_rule(const char *mode, const char *path) {
    if (verbose) {
        fprintf(stderr, "[stormo-sandbox] %s %s\n", mode, path);
    }
    if (diag_file) {
        fprintf(diag_file, "%s %s\n", mode, path);
    }
}

__attribute__((unused)) static void die(const char *what) {
    fprintf(stderr, "[stormo-sandbox] %s: %s\n", what, strerror(errno));
    exit(126);
}

static int add_path_rule(int ruleset_fd, const char *path, uint64_t rights,
                         int optional, const char *mode) {
    if (!path || !*path) {
        return 0;
    }
    int fd = open(path, O_PATH | O_CLOEXEC);
    if (fd < 0) {
        if (optional && (errno == ENOENT || errno == ENOTDIR)) {
            return 0;
        }
        fprintf(stderr, "[stormo-sandbox] cannot open %s: %s\n", path,
                strerror(errno));
        return -1;
    }
    struct stat st;
    if (fstat(fd, &st) != 0) {
        close(fd);
        return -1;
    }
    if (!S_ISDIR(st.st_mode)) {
        // File-only rights: directory-only rights make add_rule fail with EINVAL.
        rights &= (LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_READ_FILE |
                   LANDLOCK_ACCESS_FS_WRITE_FILE |
                   LANDLOCK_ACCESS_FS_TRUNCATE);
    }
    if (rights != 0) {
        struct landlock_path_beneath_attr attr;
        memset(&attr, 0, sizeof(attr));
        attr.allowed_access = rights;
        attr.parent_fd = fd;
        if (syscall(__NR_landlock_add_rule, ruleset_fd,
                    LANDLOCK_RULE_PATH_BENEATH, &attr, 0) != 0) {
            fprintf(stderr, "[stormo-sandbox] add_rule %s: %s\n", path,
                    strerror(errno));
            close(fd);
            return -1;
        }
        log_rule(mode, path);
    }
    close(fd);
    return 0;
}

static int apply_landlock(const char *root, const char *agent_dir,
                          const char *skill_dir, int skill_exec,
                          const char *upload_dir) {
    long abi = syscall(__NR_landlock_create_ruleset, NULL, 0,
                       LANDLOCK_CREATE_RULESET_VERSION);
    if (abi < 1) {
        fprintf(stderr,
                "[stormo-sandbox] Landlock is not available in this kernel "
                "(ABI query failed: %s). Set AGENT_SANDBOX=0 to disable.\n",
                strerror(errno));
        return -1;
    }
    uint64_t handled = BASE_FS_RIGHTS;
    if (abi >= 2) {
        handled |= LANDLOCK_ACCESS_FS_REFER;
    }
    if (abi >= 3) {
        handled |= LANDLOCK_ACCESS_FS_TRUNCATE;
    }
    uint64_t write_dir = WRITE_DIR_RIGHTS;
    if (abi >= 2) {
        write_dir |= LANDLOCK_ACCESS_FS_REFER;
    }
    if (abi >= 3) {
        write_dir |= LANDLOCK_ACCESS_FS_TRUNCATE;
    }

    struct landlock_ruleset_attr attr;
    memset(&attr, 0, sizeof(attr));
    attr.handled_access_fs = handled;
    int ruleset_fd = (int)syscall(__NR_landlock_create_ruleset, &attr,
                                  sizeof(attr), 0);
    if (ruleset_fd < 0) {
        fprintf(stderr, "[stormo-sandbox] landlock_create_ruleset: %s\n",
                strerror(errno));
        return -1;
    }

    // The workspace root is the isolation boundary: read/write/execute inside
    // it, nothing outside it (except the explicit runtime allow-list below).
    if (!root || !*root) {
        fprintf(stderr, "[stormo-sandbox] missing workspace root\n");
        close(ruleset_fd);
        return -1;
    }
    if (add_path_rule(ruleset_fd, root, write_dir | LANDLOCK_ACCESS_FS_EXECUTE,
                      0, "rwx") != 0) {
        close(ruleset_fd);
        return -1;
    }

    // When the workspace root is a subdirectory, the launcher has already
    // hidden sibling workspaces in a private mount namespace. Grant only
    // read-only access to the workspace parent so directory traversal and
    // `ls /workspace` work without giving write access to siblings (and as a
    // fallback if the mount namespace could not be created).
    if (strcmp(root, "/workspace") != 0) {
        if (add_path_rule(ruleset_fd, "/workspace",
                          LANDLOCK_ACCESS_FS_READ_FILE |
                              LANDLOCK_ACCESS_FS_READ_DIR,
                          1, "r-- (workspace parent)") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Per-agent private Pi state (sessions, home, tmp, settings, extensions).
    if (agent_dir && *agent_dir) {
        if (add_path_rule(ruleset_fd, agent_dir,
                          write_dir | LANDLOCK_ACCESS_FS_EXECUTE, 0,
                          "rwx") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Read-only access to this agent's runtime skill copy. Also expose the
    // whole skill tree read-only so diagnostics like `ls /data/agent-skills`
    // or inspecting a sibling skill copy work; execution remains limited to
    // this agent's own skill dir (and only when skill tools are allowed).
    if (skill_dir && *skill_dir) {
        uint64_t skill_rights = READ_EXEC_RIGHTS;
        if (!skill_exec) {
            skill_rights &= ~LANDLOCK_ACCESS_FS_EXECUTE;
        }
        if (add_path_rule(ruleset_fd, skill_dir, skill_rights, 1,
                          skill_exec ? "r-x" : "r--") != 0) {
            close(ruleset_fd);
            return -1;
        }
        if (add_path_rule(ruleset_fd, "/data/agent-skills",
                          LANDLOCK_ACCESS_FS_READ_FILE |
                              LANDLOCK_ACCESS_FS_READ_DIR,
                          1, "r-- (skill tree)") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Chat uploads live under the shared workspace root. Keep an explicit
    // read/write rule for custom upload locations as well.
    if (upload_dir && *upload_dir) {
        if (add_path_rule(ruleset_fd, upload_dir,
                          write_dir | LANDLOCK_ACCESS_FS_EXECUTE,
                          1, "rwx") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // System/runtime files (binaries, libraries, locale, CA certs, node).
    static const char *const ro_exec_dirs[] = {
        "/usr", "/bin", "/sbin", "/lib", "/lib64", "/lib32", "/etc", "/opt",
    };
    for (size_t i = 0; i < sizeof(ro_exec_dirs) / sizeof(ro_exec_dirs[0]); i++) {
        if (add_path_rule(ruleset_fd, ro_exec_dirs[i], READ_EXEC_RIGHTS, 1,
                          "r-x") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Read-only kernel/system views needed by common tools. Workspace files
    // are still protected because Landlock checks the final inode as well.
    static const char *const ro_dirs[] = {"/proc", "/sys"};
    for (size_t i = 0; i < sizeof(ro_dirs) / sizeof(ro_dirs[0]); i++) {
        if (add_path_rule(ruleset_fd, ro_dirs[i],
                          LANDLOCK_ACCESS_FS_READ_FILE |
                              LANDLOCK_ACCESS_FS_READ_DIR,
                          1, "r--") != 0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Many CLI tools hard-code /tmp instead of honoring TMPDIR; keep it
    // writable so builds and helpers do not fail with EACCES.
    if (add_path_rule(ruleset_fd, "/tmp",
                      write_dir | LANDLOCK_ACCESS_FS_EXECUTE, 1, "rwx (tmp)") !=
        0) {
        close(ruleset_fd);
        return -1;
    }

    // Essential devices.
    static const char *const rw_devices[] = {
        "/dev/null", "/dev/zero", "/dev/full", "/dev/random", "/dev/urandom",
        "/dev/tty", "/dev/ptmx",
    };
    for (size_t i = 0; i < sizeof(rw_devices) / sizeof(rw_devices[0]); i++) {
        if (add_path_rule(ruleset_fd, rw_devices[i], DEV_RIGHTS, 1, "rw-") !=
            0) {
            close(ruleset_fd);
            return -1;
        }
    }

    // Roost's control socket is required by Pi's state integration.
    const char *roost_socket = getenv("ROOST_SOCKET_PATH");
    if (roost_socket && *roost_socket) {
        if (add_path_rule(ruleset_fd, roost_socket, DEV_RIGHTS, 1, "rw-") !=
            0) {
            close(ruleset_fd);
            return -1;
        }
    }
    if (add_path_rule(ruleset_fd, "/run/roost/roost.sock", DEV_RIGHTS, 1,
                      "rw-") != 0) {
        close(ruleset_fd);
        return -1;
    }

    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) {
        fprintf(stderr, "[stormo-sandbox] PR_SET_NO_NEW_PRIVS: %s\n",
                strerror(errno));
        close(ruleset_fd);
        return -1;
    }
    if (syscall(__NR_landlock_restrict_self, ruleset_fd, 0) != 0) {
        fprintf(stderr, "[stormo-sandbox] landlock_restrict_self: %s\n",
                strerror(errno));
        close(ruleset_fd);
        return -1;
    }
    close(ruleset_fd);
    if (verbose) {
        fprintf(stderr, "[stormo-sandbox] Landlock ABI %ld applied (root=%s)\n",
                abi, root);
    }
    return 0;
}

static int path_is_strict_workspace_child(const char *path) {
    return path && strncmp(path, "/workspace/", 11) == 0 && path[11] != '\0';
}

static int path_within_root(const char *root, const char *path) {
    size_t n = strlen(root);
    if (strcmp(root, path) == 0) {
        return 1;
    }
    if (strncmp(root, path, n) != 0) {
        return 0;
    }
    return root[n - 1] == '/' || path[n] == '/';
}

// Create the missing mount-point directories for an absolute path whose
// prefix `/workspace` now lives on a private tmpfs. Reject traversal.
static int mkdir_workspace_path(const char *path) {
    if (!path_is_strict_workspace_child(path)) {
        return -1;
    }
    char buf[4096];
    if (snprintf(buf, sizeof(buf), "%s", path) >= (int)sizeof(buf)) {
        return -1;
    }
    size_t start = strlen("/workspace");
    char *p = buf + start;
    while (*p) {
        while (*p == '/') {
            p++;
        }
        if (!*p) {
            break;
        }
        char *slash = strchr(p, '/');
        if (slash) {
            *slash = '\0';
        }
        if (strcmp(p, ".") == 0 || strcmp(p, "..") == 0) {
            return -1;
        }
        if (mkdir(buf, 0755) != 0 && errno != EEXIST) {
            return -1;
        }
        struct stat st;
        if (stat(buf, &st) != 0 || !S_ISDIR(st.st_mode)) {
            return -1;
        }
        if (!slash) {
            break;
        }
        *slash = '/';
        p = slash + 1;
    }
    return 0;
}

// Hide sibling workspace directories from an agent by giving it a private
// mount namespace in which `/workspace` is an empty tmpfs containing only its
// own workspace root (plus its upload dir and the shared coordination dir).
// This works on macOS Docker Desktop FUSE/virtiofs bind mounts, where Landlock
// path-beneath rules are unreliable. Requires CAP_SYS_ADMIN in the roost
// container; failures are logged and non-fatal so older deployments can still
// start agents (Landlock remains the fallback on native filesystems).
static int isolate_workspace_mount(const char *root, const char *upload_dir,
                                   const char *cwd, int *isolated) {
    *isolated = 0;
    if (!path_is_strict_workspace_child(root)) {
        return 0;
    }
    if (unshare(CLONE_NEWNS) != 0) {
        if (diag_file) {
            fprintf(diag_file, "workspace_isolation=mountns_unavailable:%s\n",
                    strerror(errno));
        }
        if (verbose) {
            fprintf(stderr, "[stormo-sandbox] mountns unavailable: %s\n",
                    strerror(errno));
        }
        return 0;
    }
    int tmpfs_mounted = 0;
    char staging[] = "/tmp/.stormo-mount-XXXXXX";
    char src_root[4096];
    char *staging_dir = mkdtemp(staging);
    if (!staging_dir) {
        goto fail_no_staging;
    }
    if (mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL) != 0) {
        goto fail;
    }
    if (mount("/workspace", staging_dir, NULL, MS_BIND | MS_REC, NULL) != 0) {
        goto fail;
    }
    if (snprintf(src_root, sizeof(src_root), "%s%s", staging_dir, root + 10) >=
        (int)sizeof(src_root)) {
        goto fail;
    }
    struct stat st;
    if (stat(src_root, &st) != 0 || !S_ISDIR(st.st_mode)) {
        goto fail;
    }
    if (mount("tmpfs", "/workspace", "tmpfs", 0, "mode=0755") != 0) {
        goto fail;
    }
    tmpfs_mounted = 1;
    if (mkdir_workspace_path(root) != 0) {
        goto fail;
    }
    if (mount(src_root, root, NULL, MS_BIND | MS_REC, NULL) != 0) {
        goto fail;
    }
    // Keep the agent's per-chat upload directory available even when it lives
    // outside the workspace root (the default is under /workspace/.stormo-uploads).
    if (upload_dir && path_is_strict_workspace_child(upload_dir) &&
        !path_within_root(root, upload_dir)) {
        char src_upload[4096];
        if (snprintf(src_upload, sizeof(src_upload), "%s%s", staging_dir,
                     upload_dir + 10) < (int)sizeof(src_upload) &&
            stat(src_upload, &st) == 0 && S_ISDIR(st.st_mode) &&
            mkdir_workspace_path(upload_dir) == 0) {
            (void)mount(src_upload, upload_dir, NULL, MS_BIND | MS_REC, NULL);
        }
    }
    // Keep the shared team-coordination directory available without exposing
    // any other workspace folders.
    const char *coord = "/workspace/.coord";
    char src_coord[4096];
    if (snprintf(src_coord, sizeof(src_coord), "%s%s", staging_dir, coord + 10) <
            (int)sizeof(src_coord) &&
        stat(src_coord, &st) == 0 && S_ISDIR(st.st_mode) &&
        mkdir_workspace_path(coord) == 0) {
        (void)mount(src_coord, coord, NULL, MS_BIND | MS_REC, NULL);
    }
    if (umount2(staging_dir, MNT_DETACH) != 0) {
        goto fail;
    }
    rmdir(staging_dir);
    if (cwd && path_within_root(root, cwd)) {
        if (chdir(cwd) != 0) {
            (void)chdir(root);
        }
    } else {
        (void)chdir(root);
    }
    *isolated = 1;
    if (diag_file) {
        fprintf(diag_file, "workspace_isolation=mountns\nmount_root=%s\n", root);
    }
    return 0;

fail:
    if (tmpfs_mounted) {
        (void)umount2("/workspace", MNT_DETACH);
    }
    if (staging_dir) {
        (void)umount2(staging_dir, MNT_DETACH);
        rmdir(staging_dir);
    }
fail_no_staging:
    if (diag_file) {
        fprintf(diag_file, "workspace_isolation=mountns_failed:%s\n",
                strerror(errno));
    }
    if (verbose) {
        fprintf(stderr, "[stormo-sandbox] mountns setup failed: %s\n",
                strerror(errno));
    }
    return 0;
}

static int probe_workspace_access(const char *cwd, int log_results) {
    int ok = 1;
    int fd = open("/workspace", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    if (fd >= 0) {
        close(fd);
        if (log_results && diag_file) {
            fprintf(diag_file, "selftest workspace_read=ok\n");
        }
    } else {
        ok = 0;
        if (log_results && diag_file) {
            fprintf(diag_file, "selftest workspace_read=error:%s\n",
                    strerror(errno));
        }
    }
    fd = open("/tmp", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    if (fd >= 0) {
        close(fd);
        if (log_results && diag_file) {
            fprintf(diag_file, "selftest tmp_read=ok\n");
        }
    } else {
        ok = 0;
        if (log_results && diag_file) {
            fprintf(diag_file, "selftest tmp_read=error:%s\n", strerror(errno));
        }
    }
    if (cwd && *cwd) {
        char probe[4224];
        snprintf(probe, sizeof(probe), "%s/.stormo-sandbox-probe-%d", cwd,
                 (int)getpid());
        int pfd = open(probe, O_CREAT | O_EXCL | O_WRONLY | O_CLOEXEC, 0600);
        if (pfd >= 0) {
            const char okmsg[] = "ok\n";
            (void)write(pfd, okmsg, sizeof(okmsg) - 1);
            close(pfd);
            unlink(probe);
            if (log_results && diag_file) {
                fprintf(diag_file, "selftest workspace_write=ok\n");
            }
        } else {
            ok = 0;
            if (log_results && diag_file) {
                fprintf(diag_file, "selftest workspace_write=error:%s\n",
                        strerror(errno));
            }
        }
        char tprobe[128];
        snprintf(tprobe, sizeof(tprobe), "/tmp/.stormo-sandbox-probe-%d",
                 (int)getpid());
        pfd = open(tprobe, O_CREAT | O_EXCL | O_WRONLY | O_CLOEXEC, 0600);
        if (pfd >= 0) {
            close(pfd);
            unlink(tprobe);
            if (log_results && diag_file) {
                fprintf(diag_file, "selftest tmp_write=ok\n");
            }
        } else {
            ok = 0;
            if (log_results && diag_file) {
                fprintf(diag_file, "selftest tmp_write=error:%s\n",
                        strerror(errno));
            }
        }
    }
    return ok;
}

/// Test the Landlock policy in a throwaway child before restricting the real
/// Pi process. Some container filesystems/bind-mount setups reject rules on
/// /workspace even though landlock_add_rule succeeds; if that happens we fall
/// back to running without Landlock rather than wedging every agent.
static int landlock_preflight(const char *root, const char *agent_dir,
                              const char *skill_dir, int skill_exec,
                              const char *upload_dir, const char *cwd) {
    pid_t pid = fork();
    if (pid < 0) {
        return 1;
    }
    if (pid == 0) {
        diag_file = NULL;
        verbose = 0;
        if (apply_landlock(root, agent_dir, skill_dir, skill_exec, upload_dir) !=
            0) {
            _exit(3);
        }
        _exit(probe_workspace_access(cwd, 0) ? 0 : 2);
    }
    int status = 0;
    if (waitpid(pid, &status, 0) < 0) {
        return 1;
    }
    return WIFEXITED(status) && WEXITSTATUS(status) == 0;
}

static void log_selftest(const char *cwd) {
    if (!diag_file) {
        return;
    }
    (void)probe_workspace_access(cwd, 1);
    fflush(diag_file);
}

static int apply_seccomp(void) {
    // PR_SET_NO_NEW_PRIVS is also set by apply_landlock, but when Landlock is
    // skipped (e.g. FUSE workspace mounts) it must still be set before
    // installing the seccomp filter.
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) {
        fprintf(stderr, "[stormo-sandbox] PR_SET_NO_NEW_PRIVS: %s\n",
                strerror(errno));
        return -1;
    }
    static const int blocked[] = {
#ifdef SYS_ptrace
        SYS_ptrace,
#endif
#ifdef SYS_process_vm_readv
        SYS_process_vm_readv,
#endif
#ifdef SYS_process_vm_writev
        SYS_process_vm_writev,
#endif
#ifdef SYS_kcmp
        SYS_kcmp,
#endif
#ifdef SYS_mount
        SYS_mount,
#endif
#ifdef SYS_umount2
        SYS_umount2,
#endif
#ifdef SYS_pivot_root
        SYS_pivot_root,
#endif
#ifdef SYS_chroot
        SYS_chroot,
#endif
#ifdef SYS_unshare
        SYS_unshare,
#endif
#ifdef SYS_setns
        SYS_setns,
#endif
#ifdef SYS_keyctl
        SYS_keyctl,
#endif
#ifdef SYS_add_key
        SYS_add_key,
#endif
#ifdef SYS_request_key
        SYS_request_key,
#endif
#ifdef SYS_bpf
        SYS_bpf,
#endif
#ifdef SYS_perf_event_open
        SYS_perf_event_open,
#endif
#ifdef SYS_userfaultfd
        SYS_userfaultfd,
#endif
#ifdef SYS_open_by_handle_at
        SYS_open_by_handle_at,
#endif
#ifdef SYS_name_to_handle_at
        SYS_name_to_handle_at,
#endif
#ifdef SYS_init_module
        SYS_init_module,
#endif
#ifdef SYS_finit_module
        SYS_finit_module,
#endif
#ifdef SYS_delete_module
        SYS_delete_module,
#endif
#ifdef SYS_kexec_load
        SYS_kexec_load,
#endif
#ifdef SYS_kexec_file_load
        SYS_kexec_file_load,
#endif
#ifdef SYS_reboot
        SYS_reboot,
#endif
#ifdef SYS_swapon
        SYS_swapon,
#endif
#ifdef SYS_swapoff
        SYS_swapoff,
#endif
#ifdef SYS_settimeofday
        SYS_settimeofday,
#endif
#ifdef SYS_clock_settime
        SYS_clock_settime,
#endif
#ifdef SYS_clock_adjtime
        SYS_clock_adjtime,
#endif
#ifdef SYS_adjtimex
        SYS_adjtimex,
#endif
#ifdef SYS_acct
        SYS_acct,
#endif
#ifdef SYS_quotactl
        SYS_quotactl,
#endif
#ifdef SYS_syslog
        SYS_syslog,
#endif
#ifdef SYS_vhangup
        SYS_vhangup,
#endif
#ifdef SYS_iopl
        SYS_iopl,
#endif
#ifdef SYS_ioperm
        SYS_ioperm,
#endif
#ifdef SYS_lookup_dcookie
        SYS_lookup_dcookie,
#endif
#ifdef SYS_move_pages
        SYS_move_pages,
#endif
#ifdef SYS_migrate_pages
        SYS_migrate_pages,
#endif
#ifdef SYS_io_uring_setup
        SYS_io_uring_setup,
#endif
#ifdef SYS_io_uring_enter
        SYS_io_uring_enter,
#endif
#ifdef SYS_io_uring_register
        SYS_io_uring_register,
#endif
    };

#if defined(__x86_64__)
    const uint32_t expected_arch = AUDIT_ARCH_X86_64;
#elif defined(__aarch64__)
    const uint32_t expected_arch = AUDIT_ARCH_AARCH64;
#else
    // Unsupported architecture: still keep Landlock, skip seccomp.
    return 0;
#endif

    size_t count = sizeof(blocked) / sizeof(blocked[0]);
    size_t max_insns = 4 + count * 2 + 2;
    struct sock_filter *insns =
        calloc(max_insns, sizeof(struct sock_filter));
    if (!insns) {
        return -1;
    }
    size_t i = 0;
    // Validate architecture (reject foreign syscall ABIs).
    insns[i++] = (struct sock_filter)BPF_STMT(
        BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, arch));
    insns[i++] = (struct sock_filter)BPF_JUMP(
        BPF_JMP | BPF_JEQ | BPF_K, expected_arch, 1, 0);
    insns[i++] = (struct sock_filter)BPF_STMT(
        BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS);
    insns[i++] = (struct sock_filter)BPF_STMT(
        BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr));
    for (size_t b = 0; b < count; b++) {
        insns[i++] = (struct sock_filter)BPF_JUMP(
            BPF_JMP | BPF_JEQ | BPF_K, (uint32_t)blocked[b], 0, 1);
        insns[i++] = (struct sock_filter)BPF_STMT(
            BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (EPERM & SECCOMP_RET_DATA));
    }
    insns[i++] =
        (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW);

    struct sock_fprog prog;
    prog.len = (unsigned short)i;
    prog.filter = insns;
    if (prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &prog) != 0) {
        fprintf(stderr, "[stormo-sandbox] PR_SET_SECCOMP: %s\n",
                strerror(errno));
        free(insns);
        return -1;
    }
    free(insns);
    if (verbose) {
        fprintf(stderr, "[stormo-sandbox] seccomp filter applied (%zu syscalls)\n",
                count);
    }
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "usage: stormo-sandbox <program> [args...]\n");
        return 126;
    }
    verbose = getenv("STORMO_SANDBOX_VERBOSE") &&
              strcmp(getenv("STORMO_SANDBOX_VERBOSE"), "1") == 0;

    const char *root = getenv("STORMO_SANDBOX_ROOT");
    char cwd[4096];
    char cwd_root[4096];
    if (!root || !*root) {
        // Legacy agents without sandbox env: isolate to their current working
        // directory when it is inside /workspace, otherwise the workspace root.
        if (getcwd(cwd, sizeof(cwd))) {
            if (strcmp(cwd, "/workspace") == 0 ||
                strncmp(cwd, "/workspace/", 11) == 0) {
                snprintf(cwd_root, sizeof(cwd_root), "%s", cwd);
                root = cwd_root;
            }
        }
        if (!root || !*root) {
            root = "/workspace";
        }
    }

    const char *agent_dir = getenv("STORMO_SANDBOX_AGENT_DIR");
    if (!agent_dir || !*agent_dir) {
        agent_dir = getenv("PI_CODING_AGENT_DIR");
    }
    const char *skill_dir = getenv("STORMO_SANDBOX_SKILL_DIR");
    char resume_skill_dir[4096];
    if (!skill_dir || !*skill_dir) {
        const char *resume = getenv("STORMO_RESUME_SCRIPT");
        if (resume && *resume) {
            snprintf(resume_skill_dir, sizeof(resume_skill_dir), "%s", resume);
            char *slash = strrchr(resume_skill_dir, '/');
            if (slash) {
                *slash = '\0';
                skill_dir = resume_skill_dir;
            }
        }
    }
    int skill_exec = getenv("STORMO_SANDBOX_SKILL_EXEC") &&
                     strcmp(getenv("STORMO_SANDBOX_SKILL_EXEC"), "1") == 0;
    if (!getenv("STORMO_SANDBOX_SKILL_EXEC") && getenv("STORMO_SKILL_TOOLS_ALLOWED") &&
        strcmp(getenv("STORMO_SKILL_TOOLS_ALLOWED"), "1") == 0) {
        skill_exec = 1;
    }
    const char *upload_dir = getenv("STORMO_SANDBOX_UPLOAD_DIR");

    const char *current_cwd = getcwd(cwd, sizeof(cwd)) ? cwd : NULL;
    // If the configured root no longer exists, fall back to the actual working
    // directory (when it is inside /workspace) instead of refusing to start Pi.
    char fallback_root[4096];
    if (access(root, F_OK) != 0 && current_cwd &&
        strncmp(current_cwd, "/workspace", 10) == 0 &&
        (current_cwd[10] == '\0' || current_cwd[10] == '/')) {
        snprintf(fallback_root, sizeof(fallback_root), "%s", current_cwd);
        root = fallback_root;
    }

    // If the workspace root is the shared `/workspace` mount but this agent's
    // cwd is a subdirectory (for example a chat in an older default
    // workspace), isolate to that cwd. If the workspace root is already a
    // child directory, that directory is the isolation boundary.
    char boundary_buf[4096];
    const char *boundary_root = root;
    if (strcmp(root, "/workspace") == 0 && current_cwd &&
        path_is_strict_workspace_child(current_cwd)) {
        snprintf(boundary_buf, sizeof(boundary_buf), "%s", current_cwd);
        boundary_root = boundary_buf;
    }

    int shared_workspace_fs = 0;
    // Leave a small diagnostics trail inside the agent's private state dir so
    // permission issues can be inspected from inside the agent (e.g.
    // `cat "$STORMO_SANDBOX_AGENT_DIR/stormo-sandbox.log"`).
    if (agent_dir && *agent_dir) {
        char log_path[4096];
        snprintf(log_path, sizeof(log_path), "%s/stormo-sandbox.log", agent_dir);
        diag_file = fopen(log_path, "w");
        if (diag_file) {
            fprintf(diag_file, "version=%s\nroot=%s\nboundary_root=%s\ncwd=%s\n",
                    STORMO_SANDBOX_VERSION, root, boundary_root,
                    current_cwd ? current_cwd : "(unknown)");
            fprintf(diag_file, "uid=%d gid=%d\n", (int)geteuid(),
                    (int)getegid());
            fprintf(diag_file, "landlock_enabled_default=%d\n",
                    STORMO_LANDLOCK_ENABLED);
            fprintf(diag_file, "landlock_auto_disable=%d\n",
                    STORMO_LANDLOCK_AUTO_DISABLE);
            struct stat wst;
            if (stat("/workspace", &wst) == 0) {
                fprintf(diag_file,
                        "workspace_stat mode=%04o uid=%d gid=%d\n",
                        (unsigned)(wst.st_mode & 0777), (int)wst.st_uid,
                        (int)wst.st_gid);
            } else {
                fprintf(diag_file, "workspace_stat error:%s\n",
                        strerror(errno));
            }
            struct statfs wfs;
            if (statfs("/workspace", &wfs) == 0) {
                unsigned long fs_type = (unsigned long)wfs.f_type;
                fprintf(diag_file, "workspace_fs=0x%lx\n", fs_type);
                // Docker Desktop on macOS exposes host bind mounts through
                // virtiofs/gRPC-FUSE; Landlock rules can stop matching after
                // FUSE inode revalidation, causing EACCES on /workspace while
                // `/tmp` (overlayfs) still works. Record this before the
                // private mount namespace overlays `/workspace` with tmpfs.
                if (fs_type == FUSE_SUPER_MAGIC || fs_type == V9FS_MAGIC ||
                    fs_type == STORMO_MACOS_SHARED_FS_MAGIC) {
                    shared_workspace_fs = 1;
                }
            } else {
                fprintf(diag_file, "workspace_fs error:%s\n",
                        strerror(errno));
            }
        }
    }

    int workspace_isolated = 0;
    isolate_workspace_mount(boundary_root, upload_dir, current_cwd,
                            &workspace_isolated);
    if (boundary_root != root) {
        setenv("STORMO_SANDBOX_ROOT", boundary_root, 1);
    }

    int use_landlock = STORMO_LANDLOCK_ENABLED ? 1 : 0;
    int force_landlock = 0;
    const char *landlock_env = getenv("STORMO_SANDBOX_LANDLOCK");
    (void)shared_workspace_fs;
    if (landlock_env && strcmp(landlock_env, "0") == 0) {
        use_landlock = 0;
        if (diag_file) {
            fprintf(diag_file, "landlock=disabled_by_env\n");
        }
    } else if (landlock_env && strcmp(landlock_env, "1") == 0) {
        use_landlock = 1;
        force_landlock = 1;
    } else if (!STORMO_LANDLOCK_ENABLED) {
        use_landlock = 0;
        if (diag_file) {
            fprintf(diag_file, "landlock=disabled_by_default\n");
        }
    } else {
#if STORMO_LANDLOCK_AUTO_DISABLE
        if (STORMO_LANDLOCK_AUTO_DISABLE && shared_workspace_fs &&
            !force_landlock) {
            use_landlock = 0;
            if (diag_file) {
                fprintf(diag_file, "landlock=disabled_shared_workspace_fs\n");
            }
        } else if (STORMO_LANDLOCK_AUTO_DISABLE && !force_landlock &&
                   !landlock_preflight(boundary_root, agent_dir, skill_dir,
                                       skill_exec, upload_dir, current_cwd)) {
            // Some bind-mount/container setups reject rules on /workspace even
            // though add_rule succeeded. Prefer a working workspace over a
            // filesystem sandbox that blocks every command.
            use_landlock = 0;
            if (diag_file) {
                fprintf(diag_file, "landlock=disabled_preflight_failed\n");
            }
        }
#endif
    }
    if (use_landlock) {
        if (STORMO_LANDLOCK_ENABLED && !STORMO_LANDLOCK_AUTO_DISABLE &&
            !force_landlock &&
            !landlock_preflight(boundary_root, agent_dir, skill_dir,
                                skill_exec, upload_dir, current_cwd)) {
            if (diag_file) {
                fprintf(diag_file, "landlock=strict_preflight_failed\n");
                fclose(diag_file);
                diag_file = NULL;
            }
            fprintf(stderr,
                    "[stormo-sandbox] Landlock workspace preflight failed; "
                    "built with STORMO_LANDLOCK_AUTO_DISABLE=0, refusing to "
                    "start without the sandbox.\n");
            return 126;
        }
        if (apply_landlock(boundary_root, agent_dir, skill_dir, skill_exec,
                           upload_dir) != 0) {
            if (diag_file) {
                fclose(diag_file);
                diag_file = NULL;
            }
            return 126;
        }
        if (diag_file) {
            fprintf(diag_file, "landlock=applied\n");
        }
    }
    log_selftest(current_cwd);
    if (diag_file) {
        fclose(diag_file);
        diag_file = NULL;
    }
    if (apply_seccomp() != 0) {
        return 126;
    }

    const char *program = argv[1];
    execv(program, &argv[1]);
    fprintf(stderr, "[stormo-sandbox] exec %s: %s\n", program, strerror(errno));
    return 127;
}
