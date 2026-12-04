//go:build linux

package main

import "syscall"

// hardenProcess disables core dumps and ptrace attachment on Linux so embedded
// credentials in process memory are harder to inspect at runtime.
func hardenProcess() {
	const prSetDumpable = 4
	_, _, _ = syscall.Syscall(syscall.SYS_PRCTL, prSetDumpable, 0, 0)
}
