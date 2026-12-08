# @halite/session

The backend-for-frontend glue (plan section 5, Option A, the owner's choice): **the Rust app keeps
the session.** An app's Next.js server forwards only the person's session cookie to its own Rust
app on this machine, with a shared secret header (`Halite-Frontend-Secret`) proving the call came
from the local frontend. Next.js holds no tokens and no session store. The Rust API checks every
request; the frontend decides no authorisation.

```ts
import { api } from "@halite/session/next";

const servers = await api<ServerList>("GET", "/api/v1/servers"); // inside a <Suspense> hole
if (!servers.ok && servers.problem.kind === "signed-out") redirect("/auth/sign-in");
```

Settings, from the environment, checked once:
- `HALITE_API_URL`: the Rust app, `http://127.0.0.1:<port>` (or `http://[::1]:<port>`). Any other host is refused, `localhost` included, since it goes through name resolution.
- `HALITE_FRONTEND_SECRET`: at least 32 characters, the same value the Rust app is given.
- `HALITE_SESSION_COOKIE`: the Rust app's session cookie name (`__Host-halite` for Halite Deploy).

Each call waits 20 s (`API_TIMEOUT_MS`, pattern 4's "didn't answer in 20 s") before it counts as
`unreachable`. `timeoutMs` changes that for one call, for example the frame's `/me`, which is local
and answers in milliseconds, so a hung app shouldn't hold a blank page for 20 s:

```ts
const me = await api<Me>("GET", "/api/v1/me", { timeoutMs: 2_000 }); // past 2 s: unreachable
```

The limit covers the whole answer, body included. It must be a positive whole number of
milliseconds; anything else throws a `RangeError`. Other options: `body`, `ifNoneMatch` and
`idempotencyKey` (the `ApiCallOptions` type).

Only `/api/v1/…` paths are accepted, so a crafted path can't reach another route or host. Results
sort failures the way pattern 4 needs them: `unreachable`, `server`, `refused` (with `code`,
`detail` and field `errors`), or `signed-out`.
