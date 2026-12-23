![Gingersnaps](/resources/gingersnaps-small.png)

---
---

# Gingersnaps Server

An Apron compatible system in the spirit of BBSs, newsgroups, and forums.

## Reference:

* [Project README](/README.md)
* [Changelog](CHANGELOG.md)
* [To Do List](TODO.md)

## Usage

```
Usage: gingersnaps-server [(OPTIONS)]

  An Apron compatible system in the spirit of BBSs, newsgroups, and forums.

Options:

  --mode <MODE>                            Mode to run in (default: server, choices: server, help)

 Server Settings

  --cache_dir <DIR>                        Cache directory (default: cache)
  --cert <OPTION>                          Certificate handling (gen means generate if unknown, path means load the file as PEM (default: gen)
  --clean-cache                            Clean out the cache on startup, for a clean server (default: false)
  --key <OPTION>                           Private key handling (gen means generate if unknown, path means load the file as PEM (default: gen)
  --listen_addr <ADDR>                     IP address and port to listen on (default: 0.0.0.0:17187)
  --secure or --insecure                   Enable or disable TLS on listener (default: disabled)
  --tenants <TENANTS>                      A comma separated list of config files for individual tenants within the server (default: none)

Apron Setting

  --server_title <TITLE>                   Server's title, as a string (default: Gingersnaps)
  --server_description <DESCRIPTION>       Server's description, as a string (default: A Gingersnaps Server)
  --server_welcome <WELCOME>               Server's welcome message, as a string (default: Welcome to the server!)
  --default_room_title <TITLE>             Default room's title, as a string (default: Den)
  --default_room_description <DESCRIPTION> Default room's description, as a string (default: Where the pack gathers.)

 General Application Settings

  --help | -h                              Display this help message
  --version | -V                           Display version
```

---
---

©2026 Bethany Davis <ellis@despoena.com>.

