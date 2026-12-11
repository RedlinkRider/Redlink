# Resource throttling for local runs

[`throttle.sh`](../throttle.sh) is a local Linux helper for running the release
build inside a temporary systemd user scope with optional resource limits. It
does not add engine settings or change Redlink's normal launch behavior.

Build the executable, then pass ordinary Redlink arguments alongside any
limits you want to apply:

```sh
cargo build --release -p redlink
./throttle.sh --iwad freedoom2.wad --file FrozenT.wad \
  --quota 5% --ram 1G --cpu 0,1
```

All three limit flags are optional. With none supplied, the script launches
Redlink directly.

* `--quota PERCENT` caps aggregate CPU time relative to one CPU. `100%` is one
  CPU's worth of execution time; `200%` is two CPUs' worth.
* `--cpu LIST` restricts scheduling to the listed logical CPU IDs or ranges,
  such as `0,1` or `0-3`. IDs vary by machine and may be further restricted by
  the parent systemd scope.
* `--ram SIZE` sets a hard memory limit and sets the scope's swap limit to zero.
  If memory use exceeds the limit, the kernel may kill a process in the scope.

These controls require Linux, a user systemd manager, and the relevant cgroup
controllers. See the [systemd resource-control documentation](https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html).
`CPUQuota` limits CPU time; it does not lower the processor's clock frequency.
For example, `--quota 10% --cpu 0,1` still permits execution
on CPUs 0 and 1, but caps total CPU time at one tenth of a CPU. It does not
mean 10% of each CPU, and it does not behave exactly like a slower processor:
the workload can run at normal clock speed in bursts and then be throttled.
That can affect frame pacing and does not reproduce the cache, memory, or
frequency behavior of a particular weaker CPU.

With systemd's default 100 ms quota period, `10%` allows 10 ms of aggregate
CPU time per period. Parallel threads can consume that budget in less than
10 ms of wall time, after which the scope is throttled until the next period.

To observe clock speed while Redlink runs, use `turbostat` in another terminal
(it may require root privileges). See the [Linux kernel turbostat
documentation](https://docs.kernel.org/admin-guide/pm/turbostat.html):

```sh
sudo turbostat --interval 1 --show CPU,Busy%,Bzy_MHz,Avg_MHz
```

`Bzy_MHz` reports average frequency while a CPU is busy; `Avg_MHz` includes
idle time. Divide MHz by 1000 for GHz. The readings are per CPU and can vary
with workload, power limits, temperature, and the processor's frequency
scaling policy. The quota itself cannot be converted into a fixed MHz or GHz
value. `turbostat` field availability depends on the processor and kernel.

### Initial observation

An informal run was reported at `CPUQuota=10%`, `AllowedCPUs=0,1`, and a 1 GiB
memory cap: after a long load, a large map appeared to stay smoothly above 60
FPS. This is a subjective observation without captured clock, frame-time, or
throttling data, so it is not a performance result. Use Redlink's `dev frame-stats`
and record the system and scope settings for a repeatable comparison.
