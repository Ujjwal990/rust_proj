# TaskFlow API

A production-ready **task management REST API** built with Rust.

Demonstrates idiomatic Rust for backend web development: async I/O with Tokio,
a typed web framework (Axum), compile-safe database access (SQLx), JWT
authentication, structured logging, and Docker deployment.

## Tech Stack

| Layer | Crate |
|-------|-------|
| Async runtime | [tokio](https://tokio.rs) |
| Web framework | [axum](https://github.com/tokio-rs/axum) 0.7 |
| Database | [sqlx](https://github.com/launchbadis/sqlx) 0.7 + SQLite |
| Auth | [jsonwebtoken](https://github.com/Keats/jsonwebtoken) + [argon2](https://github.com/RustCrypto/password-hashes) |
| Middleware | [tower-http](https://github.com/tower-rs/tower-http) (CORS, tracing, gzip) |
| Error handling | [thiserror](https://github.com/dtolnay/thiserror) + [anyhow](https://github.com/dtolnay/anyhow) |
| Validation | [validator](https://github.com/Keats/validator) |
| Logging | [tracing](https://github.com/tokio-rs/tracing) |

## API Endpoints

```
POST   /api/v1/auth/register     Register a new user
POST   /api/v1/auth/login        Login, receive JWT

GET    /api/v1/tasks             List tasks (paginated, filterable) 🔒
POST   /api/v1/tasks             Create a task                      🔒
GET    /api/v1/tasks/:id         Get a task by ID                   🔒
PUT    /api/v1/tasks/:id         Replace a task                     🔒
DELETE /api/v1/tasks/:id         Delete a task                      🔒

GET    /api/v1/users/me          Get own profile                    🔒
PATCH  /api/v1/users/me          Update own profile                 🔒

GET    /health                   Liveness probe
```

> 🔒 = requires `Authorization: Bearer <token>` header

### Query params for `GET /api/v1/tasks`

| Param | Type | Default | Description |
|-------|------|---------|-------------|
| `page` | int | 1 | Page number |
| `per_page` | int | 20 | Items per page (max 100) |
| `status` | string | — | Filter: `todo` \| `in_progress` \| `done` \| `cancelled` |
| `priority` | string | — | Filter: `low` \| `medium` \| `high` \| `critical` |

## Getting Started

### Prerequisites

- Rust 1.78+ (`rustup update stable`)
- No external services needed — SQLite is embedded

### Run locally

```bash
# 1. Clone
git clone https://github.com/yourusername/taskflow-api
cd taskflow-api

# 2. Configure
cp .env.example .env
# Edit .env — at minimum set a strong JWT_SECRET

# 3. Run (migrations run automatically on startup)
cargo run

# Server listens on http://localhost:8080
```

### Run with Docker

```bash
docker compose up --build
```

### Run tests

```bash
cargo test
```

## Example requests

```bash
# Register
curl -s -X POST http://localhost:8080/api/v1/auth/register \
  -H "Content-Type: application/json" \
  -d '{"username":"alice","email":"alice@example.com","password":"secret123"}' | jq

# Login
TOKEN=$(curl -s -X POST http://localhost:8080/api/v1/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email":"alice@example.com","password":"secret123"}' | jq -r .token)

# Create a task
curl -s -X POST http://localhost:8080/api/v1/tasks \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"title":"Write unit tests","priority":"high"}' | jq

# List tasks
curl -s http://localhost:8080/api/v1/tasks \
  -H "Authorization: Bearer $TOKEN" | jq
```

## Project Structure

```
src/
├── main.rs          Entry point — wires everything together
├── config.rs        Config loaded from environment variables
├── db.rs            SQLite pool creation + migration runner
├── error.rs         AppError enum → HTTP responses via IntoResponse
├── routes.rs        Router construction with all route groups
├── models/
│   ├── user.rs      User row struct + request/response DTOs
│   └── task.rs      Task row struct + request/response DTOs
├── middleware/
│   └── auth.rs      AuthUser extractor — validates JWT on every protected route
└── handlers/
    ├── auth.rs      register + login
    ├── tasks.rs     CRUD for tasks
    ├── users.rs     Profile endpoints
    └── health.rs    /health liveness probe

migrations/
├── 0001_create_users.sql
└── 0002_create_tasks.sql
```

## Design Decisions

- **No ORM** — raw `sqlx::query_as` keeps SQL explicit and auditable, close to
  what you'd write in a Django `RawQuerySet`.
- **`thiserror` + `anyhow`** — `thiserror` for the public error boundary
  (`AppError → HTTP`), `anyhow` for internal plumbing errors, same pattern as
  Django's exception hierarchy.
- **Argon2id** — current OWASP-recommended password hashing algorithm.
- **`FromRef` extractor pattern** — `AuthUser` is a re-usable axum extractor
  that validates the JWT without coupling to a specific state type.
- **WAL mode** — SQLite is configured with WAL journal mode for better
  read concurrency.

## License

MIT
