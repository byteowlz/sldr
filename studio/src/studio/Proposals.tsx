// Assistant and Review (r3). Assistants never write library files: they
// file proposals, and a person keeps (applies) or reverts (discards) each
// one here or with `sldr proposal keep|revert`.

import type { Proposal } from "@/lib/api";
import { useStudio } from "./context";
import { useProposals, useReview } from "./useProposals";

function ProposalItem({ p }: { p: Proposal }) {
  const { overviews, canAssemble } = useStudio();
  const { keep, revert, busy } = useReview();
  const deck = overviews.find((o) => o.file === p.deck);
  return (
    <div className="review-item" data-proposal={p.id}>
      <div className="muted small">
        {p.actor}
        {p.confidence != null && ` · ${Math.round(p.confidence * 100)}% sure`}
        {p.reason && ` · ${p.reason}`}
      </div>
      <div>
        <b>{deck?.title ?? p.deck}</b>
        <div className="diff">
          {Object.entries(p.set).map(([field, value]) => (
            <div key={field}>
              {field}: <del>{deck?.about[field as keyof typeof deck.about] ?? "not set"}</del> <ins>{value}</ins>
            </div>
          ))}
        </div>
      </div>
      {p.id && (
        <div className="row">
          <button className="primary" disabled={!canAssemble || busy} onClick={() => keep(p.id!)}>
            Keep
          </button>
          <button disabled={!canAssemble || busy} onClick={() => revert(p.id!)}>
            Revert
          </button>
        </div>
      )}
    </div>
  );
}

export function ReviewPanel() {
  const proposals = useProposals();
  if (!proposals.length) {
    return (
      <div className="pad">
        <h3>Nothing to review</h3>
        <p className="muted small">
          When an assistant suggests a change, it waits here. Nothing is written to your files until you keep it.
        </p>
      </div>
    );
  }
  return (
    <div className="pad">
      <h3>{proposals.length} waiting</h3>
      {proposals.map((p) => (
        <ProposalItem key={p.id} p={p} />
      ))}
    </div>
  );
}

export function AssistantPanel() {
  const { state } = useStudio();
  const mine = useProposals().filter((p) => p.deck === state.tab?.file);
  return (
    <div className="pad assistant-panel">
      <h2>Assistant</h2>
      <p className="muted small">
        Assistants suggest; you decide. Their suggestions wait in Review and change nothing until you keep them.
      </p>
      <h3>Suggestions for this deck</h3>
      {mine.length ? mine.map((p) => <ProposalItem key={p.id} p={p} />) : <p className="muted small">None waiting.</p>}
      <h3>Categorise decks</h3>
      <p className="muted small">
        The deck-facts suggester asks the D3 decision model on your own GPU (through eavs) for each deck's category and
        audience, and files the confident answers here. Run it on the server's machine:
      </p>
      <pre>uv run tools/deck-facts/suggest.py --deck {state.tab?.file ?? "<deck>"}</pre>
      <h3>Other assistants</h3>
      <p className="muted small">
        Coding agents and Oqto use the same library through the <code>sldr</code> CLI and its skill (
        <code>sldr skill install</code>). Anything they propose with <code>sldr proposal add</code> appears here too.
      </p>
    </div>
  );
}
