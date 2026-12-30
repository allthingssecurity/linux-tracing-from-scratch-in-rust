//! Following a whole family: the children a program starts (fork, vfork),
//! the threads it makes (clone), and the programs they run (execve).
//!
//! When two programs of the family run at once, their stops come in an
//! order that can change from run to run. So khoji keeps each new child or
//! thread stopped until its parent waits for something (a child, a thread,
//! a pipe) or ends: then the printout comes out the same on every run.
use crate::sys;
use crate::trace::Tracer;
use std::io;

/// The calls in which a program may wait for another one: for a child to
/// end, for a thread (futex), for bytes from a pipe; and the calls that end it.
pub const WAITING: &[&str] = &[
    "wait4",
    "waitid",
    "futex",
    "read",
    "ppoll",
    "pselect6",
    "epoll_pwait",
    "nanosleep",
    "clock_nanosleep",
    "exit",
    "exit_group",
];

/// Is `pid` a thread of another program? Its card in /proc says which
/// program (thread group) it belongs to: Tgid.
fn is_thread(pid: i32) -> bool {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let tgid = status.lines().find_map(|l| l.strip_prefix("Tgid:")).unwrap_or("").trim();
    tgid != pid.to_string()
}

impl Tracer {
    /// An event stop: a fork, vfork or clone has made a new child or thread
    /// (the kernel traces it too, and says its pid in the event's message).
    pub fn event(&mut self, pid: i32, event: i32) -> io::Result<()> {
        let how = match event {
            sys::EVENT_FORK => "fork",
            sys::EVENT_VFORK => "vfork",
            sys::EVENT_CLONE => "clone",
            _ => return self.go_on(pid, 0),
        };
        let child = sys::event_message(pid)? as i32;
        let thread = is_thread(child);
        let word = if thread { "THREAD" } else { "CHILD" };
        self.tell(child, &format!("{word} of {pid} ({how})"));
        self.order.push(child);
        let program = self.programs.entry(child).or_default();
        program.parent = pid;
        program.thread = thread;
        // After a vfork the parent waits by itself until the child runs a
        // program or ends: the child must not wait for it.
        if event == sys::EVENT_VFORK {
            self.programs.get_mut(&pid).unwrap().waiting = true;
        }
        if self.programs[&child].held && self.may_go(child) {
            self.let_go(child)?;
        }
        self.go_on(pid, 0)
    }

    /// The first stop of a new child or thread: the kernel stops it with
    /// SIGSTOP before it runs anything. It goes on now, or once its parent waits.
    pub fn first_stop(&mut self, pid: i32) -> io::Result<()> {
        let program = self.programs.get_mut(&pid).unwrap();
        program.started = true;
        program.held = true;
        if self.may_go(pid) { self.let_go(pid) } else { Ok(()) }
    }

    /// May this new child or thread go on? Only once its parent is known
    /// (from the fork event) and waits, or has ended.
    fn may_go(&self, pid: i32) -> bool {
        let parent = self.programs[&pid].parent;
        parent != 0 && self.programs.get(&parent).is_none_or(|p| p.waiting)
    }

    fn let_go(&mut self, pid: i32) -> io::Result<()> {
        self.programs.get_mut(&pid).unwrap().held = false;
        self.go_on(pid, 0)
    }

    /// At a call's entry: if it is one that waits, the program's children
    /// that are kept stopped may go on now.
    pub fn check_waiting(&mut self, pid: i32, name: &str) -> io::Result<()> {
        if WAITING.contains(&name) {
            self.programs.get_mut(&pid).unwrap().waiting = true;
            self.release(pid)?;
        }
        Ok(())
    }

    /// Let the kept children of `parent` go on, the oldest first.
    pub fn release(&mut self, parent: i32) -> io::Result<()> {
        let mut held: Vec<i32> =
            self.programs.iter().filter(|(_, p)| p.parent == parent && p.held).map(|(&pid, _)| pid).collect();
        held.sort();
        for pid in held {
            self.let_go(pid)?;
        }
        Ok(())
    }
}
