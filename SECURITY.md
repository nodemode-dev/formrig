# Security policy

## Supported versions

Security fixes go into the newest release. Please update before reporting, and
check whether the problem is still there.

| Version | Supported |
| --- | --- |
| 0.13.x (latest release) | Yes |
| Anything older | No |

## Reporting a vulnerability

**Do not open a public issue for a security problem.** Use GitHub's private
reporting instead: on the repository's **Security** tab, choose **Report a
vulnerability**. Include what you found, the steps to reproduce it, the version and
platform, and what an attacker could do with it.

You can expect an acknowledgement within a week. We will keep you informed while it
is fixed and credit you in the release notes, unless you would rather not be named.

## What counts

FormRig runs on your own machine, so the things that matter most are the ways
something outside it could get in:

- **The service** binds to loopback (127.0.0.1), and the Vite dev server binds no
  external interface. Anything that makes either reachable from another machine
  without the person turning that on.
- **The window routes**: a page on another origin, or another program on the same
  machine, changing or reading what only FormRig's own window may (the engine
  routes that check the window origin and token, and the Agent link switch).
- **Local only**: on by default, and while it is on FormRig makes no network call of
  its own. Anything that makes a call anyway, or turns it off without the person.
- **Cloud service keys** kept in the system password store, or in a file only your
  account can read where no store exists: anything that leaks them into a project,
  a log, a command line or a page.
- **AI models and add-ons**: a download that is installed without matching its
  pinned commit or recorded checksum, or model code that escapes its own folder in
  the data directory.
- **Agents**: an outside program pushing a file into an open FormRig without Agent
  link switched on or the window token.
- **Files**: opening or importing rigs, models, clips or archives in a way that
  writes outside where it should.

Bugs that need someone to already control your machine, or to run a modified build
of FormRig, are ordinary bugs: please open an issue for those.
