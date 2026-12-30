# Linux Tracing from Scratch in Rust

The code of the book by Shashank Mohan Jain. The program is called `khoji`, the Hindi word for *one who searches*, a tracker. It watches other programs while they run, one more way per chapter: their cards in `/proc`, a stop at every system call (`ptrace`), its own `strace` with decoded arguments, following children and threads and attaching to a running program, a seccomp filter that makes tracing fast, calls made to fail on purpose, a small debugger with breakpoints, single steps, backtraces and a hardware watchpoint, a tracer for calls into the C library, a sampling profiler with a flame graph, the kernel's own tracers (trace events, kprobes and uprobes through tracefs), and a flight recorder for a stand-in AI agent.

khoji is one Rust program using the standard library only (no crates). The few C library functions it needs are declared by hand in one file. The programs it watches are the book's own small C programs, in `code/targets`.

The book is at https://leanpub.com/linuxtracingfromscratchinrust.

## Start

khoji needs Linux. It runs on arm64 (64-bit ARM) and on x86-64; both were tested on Ubuntu 26.04 LTS with Linux 7.0. On a Mac, the book's lab is a small Linux virtual machine made with [Lima](https://lima-vm.io), and `./run` passes each command to it:

    brew install lima
    limactl start --name khoji --cpus 4 --memory 4 --containerd none --tty=false template:ubuntu-26.04
    git clone https://github.com/allthingssecurity/linux-tracing-from-scratch-in-rust.git
    cd linux-tracing-from-scratch-in-rust/code
    ./run setup        # installs gcc, strace, ltrace and Rust in the lab, once
    ./run              # the demos so far
    ./run stops        # every stop of a program that does nothing

On your own Linux machine, skip Lima and run the same `./run` commands there.

The code of each chapter has a tag, from `ch01` to `ch11`. For chapter 4, type `git checkout ch04`.

Every demo prints the same output on every run: each runs in a fresh process-number space, the traced program's addresses are not randomised, and the book counts system calls, stops and samples instead of timing them. Some demos use `sudo` for a moment (attaching to a running program, the profiler's kernel setting, tracefs); each puts the setting back when it ends.

Trace only programs and machines that are yours. Run the demos in a virtual machine or a test machine.

The code is under the MIT licence.
