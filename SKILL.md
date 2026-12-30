---
name: choreo
description: Write, review, validate, and run Choreo BDD test suites for command-line applications, APIs, filesystems, and system interactions.
version: 1.0.0
author: Claes Adamsson
tags:
  - choreo
  - bdd
  - testing
  - cli
---

# Choreo Skill

## Overview

Use this skill to create and maintain executable behavior-driven tests in Choreo's `.chor` DSL. A Choreo file is an
executable specification: it combines readable Given-When-Then scenarios with the commands and assertions that exercise
the system under test. Choreo has built-in `Terminal`, `Web`, `FileSystem`, and `System` actors.

## When to Use

Use Choreo when the user wants to:

- Test a CLI workflow, HTTP API, filesystem behavior, or system interaction from the outside
- Turn acceptance criteria into readable, repeatable `.chor` tests
- Create, review, validate, lint, or run a Choreo test suite
- Reuse test setup or assertions through tasks and imports

## Prerequisites

Before using Choreo, check whether the CLI is available:

```bash
command -v choreo && choreo --version
```

If it is not installed, tell the user they can install it with:

```bash
cargo install choreo
```

Do not install or update tools without the user's permission.

## Authoring Workflow

1. Inspect the application, its existing tests, and the acceptance criteria. Prefer extending existing `.chor` files and
   conventions over creating parallel test structures.
2. Organize tests around one feature. Declare the actors the test actually needs, then group behavior into named
   scenarios and tests.
3. Keep each test focused on one observable behavior. Use `given` for prerequisites, `when` for the action, and `then`
   for assertions. Use test dependencies such as `Test has_succeeded PreviousTest` only when later tests require earlier
   state.
4. Prefer deterministic setup and cleanup. Use `background` for shared setup, `after` for scenario cleanup, variables
   for repeated values, and tasks for reusable drivers or assertions.
5. Keep shared task files focused. `import "relative/path.chor"` resolves relative to the importing file and imports
   only `task` and `var` definitions; scenario and settings declarations remain local to each file.
6. Validate and lint the changed files, then run them when the user requests execution or the change requires runtime
   verification.

## CLI Commands

`choreo init` creates `test.chor` in the current directory. It accepts a destination path as a positional argument and
does not overwrite an existing file:

```bash
choreo init tests/smoke.chor
```

Validate syntax without executing the suite, then lint for suggestions:

```bash
choreo validate --file tests/smoke.chor
choreo lint --file tests/smoke.chor
```

Run a suite with:

```bash
choreo run --file tests/smoke.chor
```

Add `--verbose` to a `run` command for diagnostic output. `-f` is also accepted instead of `--file` for `run`,
`validate`, and `lint`.

## DSL Shape

A minimal terminal test looks like this:

```choreo
feature "CLI version"

actors: Terminal

scenario "The version command" {
    test PrintsVersion "Show the application version" {
        given:
            Test can_start
        when:
            Terminal run "my-app --version"
        then:
            Terminal last_command succeeded
            Terminal output_contains "my-app"
    }
}
```

Use the actor appropriate to the system under test. Check the Choreo DSL reference for supported actor operations and
conditions rather than inventing keywords:
[Choreo DSL Reference](https://cladam.github.io/choreo/docs/choreo-reference/).

## Execution Safety and Reliability

Choreo tests can execute shell commands, make HTTP requests, and create or modify files. Before running a suite, inspect
the commands and targets it will affect. Do not point tests at production systems, use real credentials, or perform
destructive operations unless the user explicitly authorizes them.

- Use isolated, disposable test data and clean it up in `after` blocks where appropriate.
- Load secrets from environment variables with `env`; do not hardcode or print secret values.
- Avoid timing assumptions and arbitrary sleeps. Prefer Choreo's conditions, timeouts, and response checks.
- Keep scenarios repeatable and independent so they can be run again without manual cleanup.
- Review generated reports and temporary files as test artifacts; do not remove unrelated user data.

## Troubleshooting

- `validate` checks parsing and structure; it does not execute tests.
- `lint` reports suggestions for parsed suites; fix relevant warnings without changing intended behavior.
- If parsing fails, use the reported location and consult the DSL reference for the exact syntax.
- If an import fails, check that its path is relative to the importing file and that the file exists.
- If execution fails, distinguish a Choreo/DSL error from a failure in the system under test before changing the test.

## Example Test-Authoring Requests

| User request | Action |
|---|---|
| "Add an acceptance test for the login command" | Inspect the command and existing tests, then add a focused `.chor` scenario and validate/lint it. |
| "Check this Choreo file" | Run `choreo validate` and `choreo lint` on the requested file; do not execute it unless asked or needed. |
| "Run the API test suite" | Inspect its target URL, credentials, and side effects before running the requested `.chor` file. |

