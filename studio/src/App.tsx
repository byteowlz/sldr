import { useEffect, useState } from "react";
import { Presentation } from "lucide-react";
import { api, ApiError, setToken, type Role } from "@/lib/api";
import { useBackend } from "@/lib/backend";
import { useDark, lockSession, type Chrome, type SectionId } from "./components/chrome";
import { Studio } from "./studio/Studio";
import { Flavors } from "./sections/Flavors";
import { Layouts } from "./sections/Layouts";

function Login({ onAuthed }: { onAuthed: () => void }) {
  const [token, setTok] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setErr(null);
    setToken(token);
    try {
      await api.slides();
      onAuthed();
    } catch (e) {
      setErr(e instanceof ApiError && e.status === 401 ? "invalid token" : String(e));
      setBusy(false);
    }
  };
  return (
    <div className="sl-root flex min-h-svh items-center justify-center p-6">
      <form
        onSubmit={submit}
        className="w-full max-w-xs space-y-3 border p-5"
        style={{ borderColor: "var(--sl-border-strong)", background: "var(--sl-panel)" }}
      >
        <div className="sl-logo">
          <Presentation className="size-4" style={{ color: "var(--sl-primary)" }} />
          sldr studio
        </div>
        <p className="text-[11px]" style={{ color: "var(--sl-muted)" }}>
          access token
        </p>
        <input
          className="sl-input !h-8"
          type="password"
          value={token}
          onChange={(e) => setTok(e.target.value)}
          autoFocus
        />
        {err && (
          <p className="text-[11px]" style={{ color: "var(--sl-danger)" }}>
            {err}
          </p>
        )}
        <button className="sl-btn sl-btn-build w-full justify-center" disabled={busy}>
          {busy ? "unlocking…" : "unlock"}
        </button>
      </form>
    </div>
  );
}

export default function App() {
  const [dark, setDark] = useDark();
  const [authed, setAuthed] = useState<boolean | null>(null);
  const [section, setSection] = useState<SectionId>("studio");
  const [role, setRole] = useState<Role | null>(null);
  const backend = useBackend();

  // The role only decides what the UI offers; the server enforces it.
  useEffect(() => {
    if (!authed) return;
    backend
      .session()
      .then((s) => setRole(s.role))
      .catch(() => setRole("view"));
  }, [authed, backend]);

  useEffect(() => {
    // Only the standalone backend has a token gate; a hosted mount is
    // authenticated by its host.
    if (backend.id !== "http") {
      setAuthed(true);
      return;
    }
    api
      .slides()
      .then(() => setAuthed(true))
      .catch((e) => setAuthed(e instanceof ApiError && e.status === 401 ? false : true));
  }, [backend.id]);

  if (authed === null || (authed && role === null))
    return (
      <div
        className="sl-root flex min-h-svh items-center justify-center text-xs"
        style={{ color: "var(--sl-muted)" }}
      >
        loading…
      </div>
    );
  if (!authed) return <Login onAuthed={() => setAuthed(true)} />;

  const chrome: Chrome = { section, setSection, dark, setDark, onLock: lockSession, role: role ?? "view" };
  if (section === "studio") return <Studio chrome={chrome} />;
  if (section === "flavors") return <Flavors chrome={chrome} />;
  return <Layouts chrome={chrome} />;
}
