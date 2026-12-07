// A small dropdown in r3's menu style: closes on outside click and Escape.

import { useEffect, useRef, useState, type ReactNode } from "react";

export type MenuItem =
  | { key: string; label: string; kbd?: string; disabled?: boolean; onSelect: () => void }
  | "sep";

export function MenuButton({
  label,
  items,
  align = "left",
  title,
  pressed,
}: {
  label: ReactNode;
  items: MenuItem[];
  align?: "left" | "right";
  title?: string;
  pressed?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const host = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !host.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);
  return (
    <span className="menu-host" ref={host}>
      <button aria-expanded={open} aria-pressed={pressed} title={title} onClick={() => setOpen((o) => !o)}>
        {label}
      </button>
      {open && (
        <div className={`menu ${align === "right" ? "right" : ""}`} role="menu">
          {items.map((it, i) =>
            it === "sep" ? (
              <hr key={`sep-${i}`} />
            ) : (
              <button
                key={it.key}
                role="menuitem"
                disabled={it.disabled}
                onClick={() => {
                  setOpen(false);
                  it.onSelect();
                }}
              >
                {it.label}
                {it.kbd && <kbd>{it.kbd}</kbd>}
              </button>
            ),
          )}
        </div>
      )}
    </span>
  );
}
