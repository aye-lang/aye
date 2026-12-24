"""Times one run of a program, for the measure.py of a task."""
import subprocess

# On Linux a process starts with the peak memory of the process that exec'd
# it, so wait4 never reports less for a child of Python than Python's own 11
# MB and more. A program that this one starts begins near 1 MB.
LAUNCHER = r"""
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
static pid_t child;
static volatile sig_atomic_t expired;
static void on_alarm(int sig) { (void)sig; expired = 1; kill(child, SIGKILL); }
static double seconds(struct timeval t) { return t.tv_sec + t.tv_usec / 1e6; }
/* launcher <seconds allowed> <program> <arguments...>: prints `<exit status,
 * or minus the signal> <1 when it ran too long> <wall s> <CPU s> <peak KiB>`.
 * What the program prints goes to stderr. */
int main(int argc, char **argv) {
    struct timespec a, b;
    struct rusage use;
    int st;
    if (argc < 3) return 2;
    clock_gettime(CLOCK_MONOTONIC, &a);
    child = fork();
    if (child < 0) return 2;
    if (child == 0) {
        dup2(2, 1);
        execv(argv[2], argv + 2);
        _exit(127);
    }
    signal(SIGALRM, on_alarm);
    alarm((unsigned)atoi(argv[1]));
    while (wait4(child, &st, 0, &use) < 0)
        if (errno != EINTR) return 2;
    clock_gettime(CLOCK_MONOTONIC, &b);
#ifdef __APPLE__
    use.ru_maxrss /= 1024;
#endif
    printf("%d %d %.6f %.6f %ld\n", WIFEXITED(st) ? WEXITSTATUS(st) : -WTERMSIG(st), (int)expired,
           (b.tv_sec - a.tv_sec) + (b.tv_nsec - a.tv_nsec) / 1e9,
           seconds(use.ru_utime) + seconds(use.ru_stime), (long)use.ru_maxrss);
    return 0;
}
"""


def build_launcher(directory):
    launcher = directory / "launcher"
    subprocess.run(["cc", "-O2", "-o", launcher, "-xc", "-"], input=LAUNCHER, text=True, check=True)
    return launcher


def run(launcher, command, cwd, env=None, limit=60):
    """The wall seconds, CPU seconds and peak KiB of one run of `command`,
    whose first item is an absolute path."""
    line = subprocess.run([launcher, str(limit), *command], cwd=cwd, env=env, check=True,
                          stdout=subprocess.PIPE, text=True).stdout
    status, expired, wall, cpu, peak = line.split()
    if expired == "1":
        raise subprocess.TimeoutExpired(command, limit)
    if status != "0":
        raise subprocess.CalledProcessError(int(status), command)
    return float(wall), float(cpu), int(peak)
