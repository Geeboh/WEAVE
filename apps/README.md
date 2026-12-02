# Application boundaries

The bootstrap does not contain a running dashboard. M1 implements the native LAN service and React/TypeScript UI described in [the dashboard specification](../docs/dashboard-and-settings.md).

Planned ownership:

- `dashboard/`: accessible UI, shared explorer controls, live jobs, onboarding and settings.
- Rust application service: authorisation, operation orchestration, persistent state and API responses; business rules stay in the pure core.
- OMP/MCP/CLI clients: adapters to the same operations, not independent implementations of harvesting or policy.

The shared data explorer must support stable sort, composable filters, grouping, pagination/virtualisation, column controls, saved views and exports. Store a versioned view specification so all tables use consistent behaviour. Graph views link to the same filtered tabular data. Do not load an entire large catalogue into a browser solely to sort it.

First-run and normal dashboard access are directly available at `http://<server-LAN-IP>:8767`. The second-host test is a final-product UAT gate. A current development cycle may record an explicit waiver, but a localhost-only demonstration does not satisfy final-product qualification.

Choose and pin the frontend build dependencies in M1 after inspecting the installed runtime. Commit a lockfile and reproduce the build in CI. Do not fabricate a frontend launch command until it exists.
