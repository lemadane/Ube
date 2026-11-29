# Runnable SPA hosting example

From the repository root:

```bash
cargo build --workspace
cd examples/spa
../../target/debug/ube-compiler run App.ube
```

Open `http://localhost:8080`, click Dashboard, and refresh. Both direct navigation
and refresh load the same `index.html`; browser JavaScript selects the view.
The API message comes from `/api/hello`. Stop the server with Ctrl+C.

This small browser application needs no package install. Replace `public/` with
your React, Solid, Vue, or Angular browser build output, or change `serveStatic`
to point at that output directory. Paths are relative to the process working
directory. Keep asset URLs rooted at `/` when hosting at the root.

```bash
curl -i http://localhost:8080/dashboard
curl -I http://localhost:8080/dashboard
curl -i http://localhost:8080/api/hello
curl -i http://localhost:8080/assets/missing.js
```

The first request returns the HTML entry page, HEAD returns headers only, the API
returns `Hello from Ube`, and the missing asset returns 404.
See [SPA hosting](../../docs/spa.md) for routing rules and limitations.
