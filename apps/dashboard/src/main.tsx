import { FormEvent, ReactNode, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";

type SetupState = "loading" | "required" | "complete" | "error";
type View = "library" | "sources";
type Outcome =
  | "examined"
  | "excluded"
  | "inaccessible"
  | "unsupported"
  | "failed"
  | "omitted"
  | "stale";
type Sort = "path" | "size" | "outcome";

interface Library {
  status: string;
  assets: number;
  revisions: number;
  planned: string[];
}
interface ProjectSummary {
  projects: { project_id: string; asset_count: number; revision_count: number }[];
  project_model_available: boolean;
  assets: number;
  revisions: number;
  inventory_sources: number;
  inventory_snapshots: number;
  operations: number;
  starred_assets: number;
  ratings: number;
  comments: number;
  unknown: string[];
  planned: string[];
}

interface Coverage {
  category: string;
  entries: number;
  bytes: number;
}

interface Checkpoint {
  snapshot_id: string;
  cursor: string | null;
  complete: boolean;
}

interface Snapshot {
  snapshot_id: string;
  source_id: string;
  status: string;
  coverage: Coverage[];
  checkpoint: Checkpoint;
}

interface Source {
  source_id: string;
  label: string;
  snapshots: Snapshot[];
}

interface Member {
  source_id: string;
  snapshot_id: string;
  relative_path: string;
  kind: string;
  outcome: Outcome;
  reason: string | null;
  byte_size: number | null;
  raw_sha256: string | null;
  format_hint: string | null;
}

interface ExplorerPage {
  items: Member[];
  total: number;
  offset: number;
  limit: number;
  groups: { outcome: Outcome; count: number }[];
  coverage: Coverage[];
  status: string;
  incomplete: boolean;
}

class ApiError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function api<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, { cache: "no-store", ...init });
  const body = (await response.json().catch(() => ({}))) as { error?: string };
  if (!response.ok) {
    throw new ApiError(response.status, body.error ?? `Request failed (${response.status})`);
  }
  return body as T;
}

const outcomes: { value: "" | Outcome; label: string }[] = [
  { value: "", label: "All outcomes" },
  { value: "examined", label: "Examined" },
  { value: "excluded", label: "Excluded" },
  { value: "inaccessible", label: "Inaccessible" },
  { value: "unsupported", label: "Unsupported" },
  { value: "failed", label: "Failed" },
  { value: "omitted", label: "Omitted" },
  { value: "stale", label: "Stale" }
];

function App() {
  const [setup, setSetup] = useState<SetupState>("loading");
  const [token, setToken] = useState<string | null>(null);
  const [claimCode, setClaimCode] = useState("");
  const [claimError, setClaimError] = useState("");
  const [view, setView] = useState<View>("library");
  const [library, setLibrary] = useState<Library | null>(null);
  const [projectSummary, setProjectSummary] = useState<ProjectSummary | null>(null);
  const [sources, setSources] = useState<Source[]>([]);
  const [selectedSource, setSelectedSource] = useState<Source | null>(null);
  const [selectedSnapshot, setSelectedSnapshot] = useState<Snapshot | null>(null);
  const [dataError, setDataError] = useState("");
  const [dataLoading, setDataLoading] = useState(false);

  useEffect(() => {
    void api<{ setup: "required" | "complete" }>("/setup")
      .then((result) => setSetup(result.setup))
      .catch(() => setSetup("error"));
  }, []);

  useEffect(() => {
    if (!token) return;
    setDataError("");
    setDataLoading(true);
    void Promise.all([
      api<Library>("/api/library", { headers: authHeaders(token) }),
      api<{ items: Source[] }>("/api/sources", { headers: authHeaders(token) }),
      api<ProjectSummary>("/api/projects/summary", { headers: authHeaders(token) })
    ])
      .then(([libraryResult, sourceResult, projectResult]) => {
        setLibrary(libraryResult);
        setProjectSummary(projectResult);
        setSources(sourceResult.items);
        setSelectedSource((current) => current ?? sourceResult.items[0] ?? null);
        setSelectedSnapshot(
          (current) => current ?? sourceResult.items[0]?.snapshots[0] ?? null
        );
      })
      .catch((error: unknown) => {
        setDataError(error instanceof Error ? error.message : "Could not load dashboard");
        if (error instanceof ApiError && error.status === 401) setToken(null);
      })
      .finally(() => setDataLoading(false));
  }, [token]);

  if (!token) {
    return (
      <SetupShell
        setup={setup}
        code={claimCode}
        error={claimError}
        onCodeChange={setClaimCode}
        onClaim={(event) => {
          event.preventDefault();
          setClaimError("");
          void api<{ token: string }>("/claim", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ code: claimCode.trim() })
          })
            .then((result) => setToken(result.token))
            .catch((error: unknown) =>
              setClaimError(error instanceof Error ? error.message : "Claim failed")
            );
        }}
      />
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">WEAVE</p>
          <h1>Local explorer</h1>
        </div>
        <nav aria-label="Primary navigation">
          <button
            className={view === "library" ? "nav-button active" : "nav-button"}
            onClick={() => setView("library")}
          >
            Library
          </button>
          <button
            className={view === "sources" ? "nav-button active" : "nav-button"}
            onClick={() => setView("sources")}
          >
            Sources
          </button>
        </nav>
      </header>
      {dataError && <Status kind="error">{dataError}</Status>}
      {view === "library" ? (
        <LibraryView library={library} projectSummary={projectSummary} />
      ) : (
        <SourcesView
          token={token}
          loading={dataLoading}
          sources={sources}
          selectedSource={selectedSource}
          selectedSnapshot={selectedSnapshot}
          onSource={(source) => {
            setSelectedSource(source);
            setSelectedSnapshot(source.snapshots[0] ?? null);
          }}
          onSnapshot={setSelectedSnapshot}
        />
      )}
    </div>
  );
}

function authHeaders(token: string): HeadersInit {
  return { Authorization: `Bearer ${token}` };
}

function SetupShell({
  setup,
  code,
  error,
  onCodeChange,
  onClaim
}: {
  setup: SetupState;
  code: string;
  error: string;
  onCodeChange: (code: string) => void;
  onClaim: (event: FormEvent<HTMLFormElement>) => void;
}) {
  return (
    <main className="setup-shell">
      <div className="setup-card">
        <p className="eyebrow">WEAVE / FIRST RUN</p>
        <h1>Connect this dashboard</h1>
        <p className="lede">
          Enter the one-time setup code shown by the local WEAVE service. The session stays in
          this browser memory.
        </p>
        {setup === "loading" && <Status kind="loading">Checking setup state.</Status>}
        {setup === "error" && <Status kind="error">Could not reach the setup endpoint.</Status>}
        {setup === "complete" && (
          <Status kind="warning">This installation is already claimed. Entering a code will not replace it.</Status>
        )}
        <form onSubmit={onClaim} className="claim-form">
          <label htmlFor="setup-code">Setup code</label>
          <input
            id="setup-code"
            name="setup-code"
            value={code}
            onChange={(event) => onCodeChange(event.target.value)}
            autoComplete="off"
            inputMode="text"
            maxLength={128}
            required
          />
          <button type="submit" className="primary-button">Claim owner session</button>
        </form>
        {error && <Status kind="error">{error}</Status>}
      </div>
    </main>
  );
}

function LibraryView({
  library,
  projectSummary
}: {
  library: Library | null;
  projectSummary: ProjectSummary | null;
}) {
  if (!library) return <Status kind="loading">Loading library.</Status>;
  return (
    <main className="content-grid">
      <section className="hero-panel" aria-labelledby="library-heading">
        <p className="eyebrow">AUTHENTICATED LIBRARY</p>
        <h2 id="library-heading">What is ready now</h2>
        <p className="lede">Counts come from the authenticated local catalogue.</p>
        <div className="stat-grid">
          <Stat label="Assets" value={library.assets} />
          <Stat label="Immutable revisions" value={library.revisions} />
          <Stat label="Status" value={library.status} />
        </div>
      </section>
      <section className="panel" aria-labelledby="curation-heading">
        <h2 id="curation-heading">Curation signals</h2>
        {!projectSummary ? (
          <Status kind="loading">Loading curation summary.</Status>
        ) : (
          <>
            <p className="muted">
              Stars, ratings, and comments stay separate from immutable verification state.
            </p>
            <div className="stat-grid">
              <Stat label="Starred assets" value={projectSummary.starred_assets} />
              <Stat label="Ratings" value={projectSummary.ratings} />
              <Stat label="Comments" value={projectSummary.comments} />
            </div>
            {!projectSummary.project_model_available && (
              <Status kind="warning">
                Project grouping is not modeled yet. No projects are invented from assets.
              </Status>
            )}
          </>
        )}
      </section>
      <section className="panel" aria-labelledby="planned-heading">
        <h2 id="planned-heading">Planned actions</h2>
        <p className="muted">Unsupported actions remain visible without pretending they work.</p>
        <div className="planned-list">
          {(library.planned.length ? library.planned : ["standards", "backup", "OMP"]).map(
            (action) => <span className="planned" key={action}>{action} · planned</span>
          )}
          {projectSummary?.planned.map(
            (action) => <span className="planned" key={`project-${action}`}>{action} · planned</span>
          )}
        </div>
      </section>
    </main>
  );
}

function SourcesView({
  token,
  loading,
  sources,
  selectedSource,
  selectedSnapshot,
  onSource,
  onSnapshot
}: {
  token: string;
  loading: boolean;
  sources: Source[];
  selectedSource: Source | null;
  selectedSnapshot: Snapshot | null;
  onSource: (source: Source) => void;
  onSnapshot: (snapshot: Snapshot) => void;
}) {
  return (
    <main className="source-layout">
      <aside className="panel source-list" aria-labelledby="sources-heading">
        <h2 id="sources-heading">Sources</h2>
        {loading ? (
          <Status kind="loading">Loading sources.</Status>
        ) : sources.length === 0 ? (
          <Status kind="empty">No approved sources have an inventory snapshot.</Status>
        ) : (
          <ul>
            {sources.map((source) => (
              <li key={source.source_id}>
                <button
                  className={selectedSource?.source_id === source.source_id ? "source-button selected" : "source-button"}
                  onClick={() => onSource(source)}
                >
                  <strong>{source.label}</strong>
                  <span>{source.source_id}</span>
                  <small>{source.snapshots.length} snapshot{source.snapshots.length === 1 ? "" : "s"}</small>
                </button>
              </li>
            ))}
          </ul>
        )}
        <span className="planned">Register source · planned</span>
      </aside>
      <section className="panel inventory-panel" aria-labelledby="inventory-heading">
        {!selectedSource ? (
          <Status kind="empty">Select a source to inspect inventory.</Status>
        ) : (
          <InventoryDetail
            token={token}
            source={selectedSource}
            snapshot={selectedSnapshot}
            onSnapshot={onSnapshot}
          />
        )}
      </section>
    </main>
  );
}

function InventoryDetail({
  token,
  source,
  snapshot,
  onSnapshot
}: {
  token: string;
  source: Source;
  snapshot: Snapshot | null;
  onSnapshot: (snapshot: Snapshot) => void;
}) {
  const [text, setText] = useState("");
  const [outcome, setOutcome] = useState<"" | Outcome>("");
  const [sort, setSort] = useState<Sort>("path");
  const [descending, setDescending] = useState(false);
  const [group, setGroup] = useState(false);
  const [page, setPage] = useState<ExplorerPage | null>(null);
  const [selectedMember, setSelectedMember] = useState<Member | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [offset, setOffset] = useState(0);
  const limit = 50;

  const snapshotOptions = useMemo(() => source.snapshots, [source.snapshots]);
  useEffect(() => {
    setOffset(0);
    setSelectedMember(null);
  }, [source.source_id]);
  useEffect(() => {
    if (!snapshot) {
      setPage(null);
      return;
    }
    const params = new URLSearchParams({ sort, descending: String(descending), offset: String(offset), limit: String(limit) });
    if (text) params.set("text", text);
    if (outcome) params.set("outcome", outcome);
    if (group) params.set("group_by", "outcome");
    setLoading(true);
    setError("");
    void api<ExplorerPage>(
      `/api/sources/${encodeURIComponent(source.source_id)}/snapshots/${encodeURIComponent(snapshot.snapshot_id)}/members?${params.toString()}`,
      { headers: authHeaders(token) }
    )
      .then(setPage)
      .catch((reason: unknown) => setError(reason instanceof Error ? reason.message : "Could not load inventory"))
      .finally(() => setLoading(false));
  }, [token, source.source_id, snapshot, text, outcome, sort, descending, group, offset]);

  const apply = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setOffset(0);
  };
  const selectMember = (member: Member) => {
    setSelectedMember(member);
    void api<Member>(
      `/api/sources/${encodeURIComponent(source.source_id)}/snapshots/${encodeURIComponent(member.snapshot_id)}/members/${encodeURIComponent(member.relative_path)}`,
      { headers: authHeaders(token) }
    ).then(setSelectedMember).catch(() => setSelectedMember(member));
  };

  return (
    <>
      <div className="detail-header">
        <div>
          <p className="eyebrow">SOURCE / INVENTORY DETAIL</p>
          <h2 id="inventory-heading">{source.label}</h2>
          <p className="identifier">Source ID {source.source_id}</p>
        </div>
        <label className="compact-field">
          Snapshot
          <select
            value={snapshot?.snapshot_id ?? ""}
            onChange={(event) => {
              const next = snapshotOptions.find((item) => item.snapshot_id === event.target.value);
              if (next) onSnapshot(next);
            }}
          >
            <option value="">No snapshot</option>
            {snapshotOptions.map((item) => <option value={item.snapshot_id} key={item.snapshot_id}>{item.snapshot_id} · {item.status}</option>)}
          </select>
        </label>
      </div>
      {!snapshot ? (
        <Status kind="empty">No inventory snapshot exists for this source.</Status>
      ) : (
        <>
          <div className="coverage-strip">
            <span>Snapshot <strong>{snapshot.snapshot_id}</strong></span>
            <span>Status <strong>{snapshot.status}</strong></span>
            <span>Coverage <strong>{snapshot.coverage.reduce((sum, item) => sum + item.entries, 0)} entries</strong></span>
            <span>Checkpoint <strong>{snapshot.checkpoint.complete ? "complete" : "incomplete"}</strong></span>
          </div>
          <form className="explorer-controls" onSubmit={apply}>
            <label>
              Search relative path
              <input value={text} onChange={(event) => setText(event.target.value)} placeholder="e.g. src" maxLength={256} />
            </label>
            <label>
              Outcome
              <select value={outcome} onChange={(event) => { setOutcome(event.target.value as "" | Outcome); setOffset(0); }}>
                {outcomes.map((item) => <option value={item.value} key={item.value}>{item.label}</option>)}
              </select>
            </label>
            <label>
              Sort
              <select value={sort} onChange={(event) => { setSort(event.target.value as Sort); setOffset(0); }}>
                <option value="path">Path</option><option value="size">Size</option><option value="outcome">Outcome</option>
              </select>
            </label>
            <label className="check-field"><input type="checkbox" checked={descending} onChange={(event) => { setDescending(event.target.checked); setOffset(0); }} /> Descending</label>
            <label className="check-field"><input type="checkbox" checked={group} onChange={(event) => setGroup(event.target.checked)} /> Group outcomes</label>
            <button type="submit" className="secondary-button">Apply query</button>
          </form>
          {loading && <Status kind="loading">Loading bounded inventory page.</Status>}
          {error && <Status kind="error">{error}</Status>}
          {page?.incomplete && <Status kind="warning">This inventory is incomplete. Missing entries are not treated as empty.</Status>}
          {page?.items.some((item) => item.outcome === "stale") && (
            <Status kind="warning">This page contains stale members. Review the snapshot before reuse.</Status>
          )}
          {page && page.total === 0 && !loading && <Status kind="empty">No inventory members match this query.</Status>}
          {page && page.total > 0 && (
            <>
              {group && <div className="group-list" aria-label="Outcome groups">{page.groups.map((item) => <span key={item.outcome}>{item.outcome}: {item.count}</span>)}</div>}
              <div className="table-wrap">
                <table>
                  <caption>{page.total} matching inventory member{page.total === 1 ? "" : "s"}</caption>
                  <thead><tr><th scope="col">Relative path</th><th scope="col">Outcome</th><th scope="col">Kind</th><th scope="col">Bytes</th><th scope="col">Raw SHA-256</th></tr></thead>
                  <tbody>{page.items.map((member) => (
                    <tr key={member.relative_path}>
                      <th scope="row"><button className="link-button" onClick={() => selectMember(member)}>{member.relative_path}</button></th>
                      <td><span className={`outcome outcome-${member.outcome}`}>{member.outcome}</span>{member.reason && <small className="reason">{member.reason}</small>}</td>
                      <td>{member.kind}</td>
                      <td>{member.byte_size ?? "unknown"}</td>
                      <td className="digest">{member.raw_sha256 ?? "not available"}</td>
                    </tr>
                  ))}</tbody>
                </table>
              </div>
              <div className="pagination"><span>Showing {offset + 1} to {Math.min(offset + limit, page.total)} of {page.total}</span><div><button className="secondary-button" disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - limit))}>Previous</button><button className="secondary-button" disabled={offset + limit >= page.total} onClick={() => setOffset(offset + limit)}>Next</button></div></div>
            </>
          )}
          {selectedMember && <MemberDetail member={selectedMember} />}
        </>
      )}
    </>
  );
}

function MemberDetail({ member }: { member: Member }) {
  return (
    <section className="member-detail" aria-labelledby="member-heading">
      <p className="eyebrow">SELECTED MEMBER</p>
      <h3 id="member-heading">{member.relative_path}</h3>
      <dl className="metadata">
        <dt>Source ID</dt><dd>{member.source_id}</dd>
        <dt>Snapshot ID</dt><dd>{member.snapshot_id}</dd>
        <dt>Format hint</dt><dd>{member.format_hint ?? "not available"}</dd>
        <dt>Raw SHA-256</dt><dd className="digest">{member.raw_sha256 ?? "not available"}</dd>
      </dl>
    </section>
  );
}

function Stat({ label, value }: { label: string; value: number | string }) {
  return <div className="stat"><span>{label}</span><strong>{value}</strong></div>;
}

function Status({ kind, children }: { kind: "loading" | "empty" | "warning" | "error"; children: ReactNode }) {
  return <div className={`status status-${kind}`} role={kind === "error" ? "alert" : undefined}>{children}</div>;
}

createRoot(document.getElementById("root")!).render(<App />);
