# Hosting a single-page application

Ube serves a browser-rendered React, Solid, Vue, or Angular application's built
HTML, JavaScript, CSS, and assets alongside Ube API routes.

Build your frontend with its existing build script (typically `npm run build`).
Point Ube at the directory containing the generated `index.html`. Vite projects
normally use `dist`; use your Angular project's configured browser output directory.
Run Ube from the directory against which the configured path should resolve.

```ube
class App {
    start() {
        final server = new Server()
        server.get('/api/hello', (Request request) => Response.ok('Hello from Ube'))
        server.serveStatic('frontend/dist', 'index.html')
        server.start(8080)
    }
}
```

Open `http://localhost:8080`. The browser runs the application and can call
`fetch('/api/hello')` on the same origin. No JavaScript runtime is needed to serve
these built files. During development, run the frontend development server
separately and configure its `/api` proxy to Ube for hot reload.

## Routing behavior

- `serveStatic(directory)` enables static GET and HEAD requests without fallback.
- `serveStatic(directory, fallback)` also serves a relative HTML fallback file for
  missing extensionless frontend paths, such as `/dashboard` and `/users/42`.
- `/` serves `index.html`; if absent, the configured fallback is used.
- Exact explicit routes take precedence. A registered path with another method
  does not become a frontend navigation request.
- `/api` and its descendants are reserved for API routes and return 404 when
  unregistered. Explicit routes can use any path.
- Missing `/assets/...`, `/static/...`, and paths with a file extension return 404.
  This means frontend routes containing a dot in their final segment do not fall
  back. Put extensionless assets under `/assets` or `/static`.
- Only GET and HEAD use static hosting or fallback. HEAD returns the same length
  and content type as GET, without a body.
- Queries do not affect file lookup. URL paths are percent-decoded once. Hidden
  path components, traversal, symlinks, and non-regular files are rejected;
  malformed percent encodings return 400.
- There is no directory listing. The fallback must be an existing public `.html`
  file beneath the static root; invalid configuration raises a runtime error.

Configure hosting before `start()`. A later `serveStatic` call replaces the
previous configuration. The same routing applies to HTTP/1.1, HTTP/2, and HTTP/3.

Only put public files in the configured directory. Keep that directory and its
parents under trusted control: filesystem checks and reads are separate operations.
Reads are synchronous and buffer the complete file. Range requests, compression,
and cache validators are not implemented.

See the [runnable SPA example](../examples/spa/README.md).
