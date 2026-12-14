# conventions

less, but clear.

## words

- english, lowercase, plain. one word for each thing.
- short sentences. if a line can go, it goes.
- say only what is true today. no promises, no hype.

## files

- `kebab-case`, named after what they are: `cover.webp`, not `banner-final-2.webp`.
- variants go last: `-mobile`, `-wide`, `-dark`, `-light`.
- one folder, one job: `art/` is drawn once, `chart/` redraws itself every day.
- the daily drawing lives in the `daily` branch, always as one commit. `main` stays still.

## commits

`type(scope): what changes`, in the imperative, lowercase, up to 72 characters, no period.

| type | for |
|---|---|
| `feat` | something new to see |
| `fix` | something that was wrong |
| `docs` | words |
| `refactor` | same result, better code |
| `ci` | what runs by itself |
| `chore` | upkeep |

the scope is the part it touches: `art`, `chart` or `readme`. if none fits, no scope.

one idea per commit. a branch is `type/short-name`.

## limits

- no secrets, no private names, no third-party widgets.
- every action is pinned to a commit.
- everything has to read well in dark, in light and on a phone.
- motion is slow, loops without a cut, and never carries the meaning alone.
