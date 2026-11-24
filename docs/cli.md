# Chatnip on the command line

Chatnip is one program under two names. `chatnip` is the application: with no arguments it opens the window, and it takes only the application commands, `open`, `mcp`, `plugin`, `skill`, `path`, `completion`, `config`, `version` and `help`. `cnip` is the command line tool: with no arguments it prints its help, `cnip open` opens the window, and every resource command below runs through it and can do everything the app can.

```bash
cnip conversations get --limit 10
cnip person get --person-id 3f2c…
cnip search get --input '{"query":"from:anna in:design has:file"}'
cnip event create --file event.json
cnip draft update --set input.conversation_id=ID --set input.markdown="Half a thought"
```

## Putting it on your PATH

Installed with Homebrew or with `just install` from the repo, `chatnip` and `cnip` are already on your PATH. Otherwise press **Add to PATH** under Settings, Intelligence, or run:

```bash
/Applications/Chatnip.app/Contents/MacOS/chatnip path install
```

This links the binary into `~/.local/bin`. Make sure that folder is on your PATH.

## How commands are named

The grammar is `chatnip <resource> <verb>`. The verbs are `get` (reads), `create` (adds), `update` (changes) and `delete` (removes). In the engine they are named `get_`, `post_`, `put_` and `delete_`:

| Engine name | Command |
|---|---|
| `get_conversations` | `cnip conversations get` |
| `post_message` | `cnip message create` |
| `put_conversation_read` | `cnip conversation-read update` |
| `delete_person_identity` | `cnip person-identity delete` |
| `delete_lock` | `cnip lock delete` |

**Arguments**
- Flags are the parameter names in kebab case, such as `--person-id`.
- Many commands take one `--input` object with snake case fields.
- `--set key=value` sets one argument; repeat it, and use dots to nest (`--set input.content=Hi`).
- `--data '{…}'` or `--data @file.json` passes every argument at once; `--file path` reads them from a file, `-` from stdin.

**Output**
- A table on a terminal, JSON in a pipe. `--json` forces JSON, `--raw` prints it compact, `--plain` prints tab separated lines.
- `--limit`, `--cursor`, `--fields a,b.c`, `--sort field[:desc]`, `--query key=value`, `--format concise|detailed`, `--jq EXPR` and `--template TEXT|@FILE` work on every command.
- Exit codes: 0 ok, 1 failure, 2 usage, 3 refused by the provider, 4 not connected or locked, 130 interrupted.

`cnip help` prints the full manual, `cnip help <resource> <verb>` one command with an example. `cnip commands` lists every command; `cnip commands --json` adds the input schemas.

## Configs

`~/.chatnip/config.yaml` holds named configs: `app` for your data and `mock` for the mock accounts in `~/.chatnip-mock`. Pick one with `--config mock` or `CHATNIP_CONFIG=mock`, or pin a folder to one with `cnip config local mock`. `cnip config get` shows every value and where it came from.

## How it reaches the app

- **The app is open:** the command goes to it over a private socket in Chatnip's data folder. The window updates at once.
- **The app is closed:** the same engine starts without a window, answers and exits.

Either way it runs the same code as the buttons in the app. If the Touch ID lock is on, the command asks for Touch ID first.

## Claude Code plugin

```bash
cnip plugin install                 # your data
cnip plugin install --config mock   # the mock accounts
cnip plugin desktop                 # the same server in Claude Desktop
```

This writes `~/.chatnip/plugin` and installs `chatnip@chatnip` through the `claude` command. The plugin holds a skill that explains Chatnip to Claude and `cnip mcp`, which serves every command as a tool named `<resource>_<verb>` and a live run page. Tools that send, change or delete something ask you first. Run it from the linked `chatnip`, never from a build under `target/`, which it refuses; `just install` does this for you. `cnip plugin status` shows what is installed and exits 3 when it is behind this binary; `cnip skill install` installs only the skill.

## Other tools

- `cnip call <engine name> --data '{…}'` runs any command by its engine name.
- `cnip completion --auto` installs shell completion; `cnip completion zsh` prints it.
- `cnip version` prints the version.
