# Security Policy

Português: [docs/pt-BR/security/vulnerability-reporting.md](docs/pt-BR/security/vulnerability-reporting.md)

## Supported versions

Vitral has not published a release yet. Until it does, security fixes go to the `main` branch. After the first release, fixes are published for the latest version.

## Reporting a vulnerability

**Do not open a public issue for a security problem.** Report it privately instead:

1. Go to the [Security tab](https://github.com/BadTonho/vitral/security/advisories/new) of the repository and choose **Report a vulnerability**.
2. Describe the problem, the commit or version, the operating system (Windows, Linux or macOS) and the steps to reproduce it.
3. Do not include real credentials, tokens or private files in the report. Redact them first.

You can expect an acknowledgement within a few days and updates as the fix progresses. Once a fix is available, the advisory is published and you are credited, unless you prefer to stay anonymous.

## What is in scope

- Memory safety problems, panics or hangs that untrusted input can trigger, such as image, SVG, font or text data passed to the framework.
- Embedded webviews: content escaping the boundaries the framework promises to the application.
- The dependencies the framework pulls in and the CI workflows of this repository.

Problems in an application built with Vitral should be reported to that application, unless Vitral fails to enforce a boundary it documents.
