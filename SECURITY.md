# Security policy

## Supported versions

Nothing is released yet. Version 0.1 is being built, and there is no download to install.

Once releases exist, security fixes go into the latest published release. Older releases do not receive
backported fixes, so upgrade to the newest version first and check whether the problem still occurs.

## Report a vulnerability

Report vulnerabilities privately. Open the repository's **Security** tab and choose **Report a
vulnerability** if available. If the button is unavailable, use the contact listed on the
[16X Brains](https://16xbrains.com/) site to ask for a private reporting channel before you share
vulnerability details.

Include:

- the affected part: the studio's window and its screens, the boundary to the engine, the live view, or a
  build or release workflow
- the studio's version, the engine's version (the studio shows it), and your operating system
- reproduction steps, using a small made-up project where possible
- what you expected to happen, and what an attacker gains

Leave out personal paths, file names, user names and credentials.

Use the private report for follow-up. Tell the maintainer if you prefer to stay anonymous in the changelog.

## Scope

GameStudio16x reads a project's files. It starts the engine's program as a separate process and reads the
JSON that the program prints. Through the engine, it starts a web server for the live view. The server
listens on 127.0.0.1 only. Inside a project, the studio writes only under `.gamestudio16x/`.
Its own settings and its picture cache go to the system's folders for the app. It never sees or stores an
agent's credentials. In 0.1 it does not contact the network.

In-scope reports include:

- the studio writing, renaming or deleting a file outside `.gamestudio16x/` in a project, or outside its own
  folders
- a crafted project file, file name or engine output that makes the studio run a program, read or change
  files outside the project, or put markup or script into its screens
- the live view's server being reachable from another machine, or the studio's window loading content from
  the network
- anything that sends data off the machine without the user's approval
- weaknesses in the build and release workflows, once they exist
