# Phase E4 — Stadium Editor

Stacked implementation candidate on E3; intermediate acceptance deferred.

- Two concise tabs: known native capacity values as reversible drafts, and read-only identity, owner, city, coordinates and explicit name provenance.
- Shared bounds with domain validators. The editor constrains seating to current capacity and guides reductions in the correct order; the transaction validator independently rejects inconsistent seating/capacity.
- External language database names remain distinguishable from inline save names and are never written. All entity diff labels use the appropriate field registry.
- Typecheck and two focused Vitest tests passed; added desktop/mobile capacity/provenance/undo regression. Full aggregate checks and native UAT remain pending. Production Save As remains preview-only.
