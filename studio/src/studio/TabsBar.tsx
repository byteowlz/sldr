// Open decks as document tabs, the way an office suite opens files.

import { useBackend } from "@/lib/backend";
import type { Chrome } from "../components/chrome";
import { useStudio } from "./context";
import { Icon } from "./icons";
import { MenuButton } from "./Menu";

export function TabsBar({ chrome }: { chrome: Chrome }) {
  const { state, overviews } = useStudio();
  const backend = useBackend();
  const titleOf = (file: string) => {
    const o = overviews.find((d) => d.file === file);
    return o?.title ?? o?.name ?? file;
  };
  const closed = overviews.filter((o) => !state.tabs.some((t) => t.file === o.file));
  return (
    <header className="tabs" role="tablist" aria-label="Open presentations">
      <span className="brand">sldr</span>
      {state.tabs.map((t, i) => (
        <div key={t.file} className={`tab ${i === state.active ? "on" : ""}`}>
          <button
            className="tab-open"
            role="tab"
            aria-selected={i === state.active}
            title={`playlists/${t.file}.toml`}
            onClick={() => state.activate(i)}
          >
            {titleOf(t.file)}
          </button>
          <button className="tab-x" aria-label={`Close ${titleOf(t.file)}`} onClick={() => state.close(i)}>
            <Icon name="x" />
          </button>
        </div>
      ))}
      <span className="tab-new">
        <MenuButton
          label={<Icon name="plus" />}
          title="Open a presentation"
          items={
            closed.length
              ? closed.map((o) => ({ key: o.file, label: o.title ?? o.name, onSelect: () => state.open(o.file) }))
              : [{ key: "none", label: "All presentations are open", disabled: true, onSelect: () => {} }]
          }
        />
      </span>
      <span className="grow" />
      <span className="ghost-menu">
        <MenuButton
          label={<><Icon name="grid" />Library</>}
          align="right"
          pressed={!state.tab}
          items={[
            { key: "decks", label: "All presentations", onSelect: () => state.activate(-1) },
            { key: "flavors", label: "Flavors", onSelect: () => chrome.setSection("flavors") },
            { key: "layouts", label: "Layouts", onSelect: () => chrome.setSection("layouts") },
          ]}
        />
      </span>
      {chrome.role !== "edit" && (
        <span
          className="role-badge"
          title={
            chrome.role === "view"
              ? "Read-only access: browse, preview and download."
              : "You can build and save decks, but not change slides, flavors or layouts."
          }
        >
          {chrome.role === "view" ? "View only" : "Assemble"}
        </span>
      )}
      <button className="ghost icon" title={chrome.dark ? "Light theme" : "Dark theme"} onClick={() => chrome.setDark(!chrome.dark)}>
        <Icon name={chrome.dark ? "sun" : "moon"} />
      </button>
      {backend.id === "http" && (
        <button className="ghost icon" title="Lock: forget the access token on this device" onClick={chrome.onLock}>
          <Icon name="lock" />
        </button>
      )}
    </header>
  );
}
