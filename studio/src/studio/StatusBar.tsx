// r3's status line: position, the deck's file, what waits for review, access.

import { useStudio } from "./context";
import { useProposals } from "./useProposals";

export function StatusBar() {
  const { state, deck, role } = useStudio();
  const waiting = useProposals().length;
  const tab = state.tab;
  const count = deck?.slides.length ?? 0;
  return (
    <footer className="status">
      {tab && deck ? (
        <>
          <span>
            Slide {Math.min(tab.sel + 1, count)} of {count}
          </span>
          <span className="muted">
            <code>playlists/{tab.file}.toml</code>
          </span>
        </>
      ) : (
        <span>Library</span>
      )}
      <span className="grow" />
      {waiting > 0 && (
        <button className="link" onClick={() => { if (tab) { state.update({ mode: "edit" }); state.setPanel("review"); } }}>
          {waiting} proposal{waiting === 1 ? "" : "s"} waiting
        </button>
      )}
      <span className="muted">{role === "edit" ? "Edit access" : role === "assemble" ? "Assemble access" : "View-only access"} · files are the truth</span>
    </footer>
  );
}
