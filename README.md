# Digital Wallet Rust

A full-stack multi-currency digital wallet platform built with [Laravel for Rust](https://laravel.com/rust/docs) (`laravel-rust 0.3`), PostgreSQL, and an Inertia v3 + React 19 + TypeScript + Tailwind CSS v4 frontend.

## Features & Core Modules (`src/modules/`)

- **Identity & Auth** (`/api/v1/auth/*`, `/api/v1/me/*`)
  - User registration, login, and personal access token guard (`ApiTokens`)
  - Email verification, password reset flows, and route throttling
  - Wallet PIN management, multi-device logout, and account deactivation
- **Double-Entry Ledger & FX** (`/api/v1/currencies`, `/api/v1/fx/quote`)
  - Integer minor-unit `Money(i64)` arithmetic (`src/shared/money.rs`) with checked overflow protection and basis-point fee calculation
  - Double-entry accounting engine and full ledger reconciliation
  - Multi-currency FX quoting with configurable drift tolerance
- **Wallet Operations** (`/api/v1/wallet/*`)
  - Wallet summary, linked bank accounts, and transaction history with receipts
  - Deposits with receipt upload/download, P2P & cross-currency transfers with quoting, and withdrawals with cancellation
  - CSV statement export and freeze/limit enforcement
- **Savings Vaults** (`/api/v1/savings/*`)
  - Configurable savings plans with per-currency minimums
  - Vault lifecycle management (open, fund, withdraw, close) and automated interest accrual payouts
- **Social, Chat & Payment Requests** (`/api/v1/friends/*`, `/api/v1/conversations/*`, `/api/v1/payment-requests/*`)
  - Friend requests, friend management, and user blocking
  - Direct messaging and in-chat payment requests (pay, decline, cancel)
  - Private real-time broadcast channels (`user.{user_id}`, `conversation.{conversation_id}`)
- **Notifications & Support** (`/api/v1/notifications/*`, `/api/v1/support/*`)
  - In-app and email notifications
  - Support tickets with replies and file attachments (remains accessible even if a wallet is frozen)
- **Admin & RBAC** (`/api/v1/admin/*`)
  - Role-based access control (roles, permissions, staff management) and audit logs
  - Currency and FX rate management with revision history, platform settings, and treasury summary
  - Ledger reconciliation, deposit/withdrawal moderation, user freeze/limit controls, savings plan administration, and support desk management

## Tech Stack & Prerequisites

- **Backend**: Rust 1.99+ (Edition 2024), `laravel-rust` 0.3, Tokio
- **Frontend**: Node.js 22+ / 24+, React 19, Inertia v3, TypeScript, Tailwind CSS v4, Vite Plus
- **Database**: PostgreSQL (CI tests against PostgreSQL 18)
- **Optional Infrastructure**: Redis and Laravel Reverb for queues, caching, and real-time broadcasting

## Getting Started

1. **Clone the repository**

   ```bash
   git clone https://github.com/walidez123/digital-wallet-rust.git
   cd digital-wallet-rust
   ```

2. **Configure environment variables**

   Copy `.env.example` to `.env` and update `DATABASE_URL` and any wallet settings:

   ```bash
   cp .env.example .env
   ```

   Key wallet environment variables (`src/config/wallet.rs`):
   - `WALLET_BASE_CURRENCY` (default: `USD`)
   - `WALLET_TOKEN_TTL_DAYS` (default: `30`)
   - `WALLET_VERIFICATION_TTL_MINUTES` (default: `60`)
   - `WALLET_PASSWORD_RESET_TTL_MINUTES` (default: `60`)
   - `WALLET_FX_DRIFT_TOLERANCE_BPS` (default: `50`)

3. **Install frontend dependencies**

   ```bash
   npm install
   ```

4. **Run database migrations and bootstrap commands**

   ```bash
   cargo run -- migrate
   cargo run -- admin:seed-super-admin
   cargo run -- ledger:seed-defaults
   ```

5. **Start the development servers**

   Runs the Rust HTTP server, queue worker, and Vite dev server concurrently:

   ```bash
   npm run dev
   ```

## Console Commands & Scheduled Jobs

### Available Commands

- `cargo run -- admin:seed-super-admin` — Bootstrap or promote the Super Admin account and seed default RBAC roles and permissions
- `cargo run -- ledger:seed-defaults` — Ensure system ledger accounts exist for all active currencies
- `cargo run -- ledger:reconcile` — Verify full double-entry ledger balance and per-account integrity across all currencies
- `cargo run -- savings:accrue-interest` — Process all due daily, weekly, and monthly savings interest payouts

### Scheduled Tasks (`src/console/mod.rs`)

- `RunSavingsInterestAccrual` — Runs hourly (`without_overlapping`, `on_one_runner`)
- `RunDailyReconciliation` — Runs daily at `02:00` (`without_overlapping`, `on_one_runner`)

## Project Structure

```text
├── .github/workflows/ci.yml   # GitHub Actions CI (Rust & Frontend jobs)
├── database/
│   ├── migrations/            # PostgreSQL schema migrations
│   └── seeders/               # Database seeders
├── resources/
│   ├── css/                   # Tailwind CSS entrypoints
│   ├── js/                    # Inertia React pages & TypeScript frontend
│   └── views/                 # Root HTML shell
├── src/
│   ├── config/                # App, DB, CORS, services, and wallet config
│   ├── console/               # Scheduled jobs & CLI commands
│   ├── http/                  # Web handlers & Inertia middleware
│   ├── models/                # Core models (User, etc.)
│   ├── modules/               # Domain modules (admin, identity, ledger, notifications, savings, social, support, wallet)
│   ├── routes/                # Web, API (`/api/v1`), and broadcast channel routes
│   ├── shared/                # Shared domain errors, audit helpers, and Money type
│   └── app.rs                 # Application configuration & wiring
└── tests/                     # Integration & feature test suites
```

## Testing & Quality Checks

The checks below match the CI pipeline in `.github/workflows/ci.yml`:

### Backend (Rust)

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

### Frontend (TypeScript / React)

```bash
npm run types:check
npm run check
npm run build
```

## License

This project is open-sourced software licensed under the [MIT license](LICENSE.md).
