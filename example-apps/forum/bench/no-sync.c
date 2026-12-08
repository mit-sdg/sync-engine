#include <stdatomic.h>
#include <stdio.h>
#include <unistd.h>

/* Diagnostic only. Use on a disposable journal copy. */
static _Atomic unsigned long data_calls;
static _Atomic unsigned long metadata_calls;

int fsync(int fd) {
    (void)fd;
    atomic_fetch_add_explicit(&metadata_calls, 1, memory_order_relaxed);
    return 0;
}

int fdatasync(int fd) {
    (void)fd;
    atomic_fetch_add_explicit(&data_calls, 1, memory_order_relaxed);
    return 0;
}

__attribute__((destructor))
static void report_skipped_calls(void) {
    fprintf(stderr, "No-sync diagnostic: skipped %lu fdatasync and %lu fsync calls\n",
            atomic_load(&data_calls), atomic_load(&metadata_calls));
}
