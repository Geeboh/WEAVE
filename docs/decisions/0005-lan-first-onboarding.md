# ADR 0005: LAN access from first launch

Status: accepted; explicit user requirement.

## Context

WEAVE must be usable from other devices on the LAN, including first-run onboarding. Requiring a local-only initial setup or a tunnel would fail the user's requirement.

## Decision

The default listener is `0.0.0.0:8767`. Serve a minimal setup shell from first launch, print detected LAN URLs and a terminal QR code, and use a strong one-time setup code from the server console. The code expires, is rate-limited, never appears in logs, and is consumed by an atomic first-owner claim. The QR contains only the LAN URL. Print the expiring owner/setup code separately. Never include it in a QR, URL fragment, query string or access log.

Before successful claim, all library data, mutation APIs, source browsing and agent actions are denied. Host/origin checks, setup throttling, supported TLS/reverse proxy options and session protection remain required. The service runs unprivileged. Loopback-only access is an explicit optional setting, never a silent fallback.

## Consequences

The final M1 release gate must demonstrate first-run onboarding and authenticated service access from an actual second LAN host. An isolated network namespace supplies supplementary CI coverage only; it cannot satisfy that release gate. Doctor identifies firewall, interface, bind and route issues and prints actionable diagnostics. LAN binding alone is not proof of reachability, and reachability is not anonymous authorization.
