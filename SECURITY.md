# Security policy

Do not open a public issue for a vulnerability. Use **Report a vulnerability** in the Security tab of the repository.

Include the version, the operating system, the steps to reproduce it and the impact you expect.

There is no stable release yet. Fixes go to the main branch.

Reports that matter most: deleting or changing files outside the intended target, gaining privileges, loading code from an unexpected place, and running commands taken from input. The design is described in [docs/SECURITY_MODEL.md](docs/SECURITY_MODEL.md).
