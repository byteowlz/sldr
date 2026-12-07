// Pending proposals and the two things a person can do with one.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useBackend } from "@/lib/backend";
import { errorText, type Proposal } from "@/lib/api";
import { useStudio } from "./context";

export function useProposals(): Proposal[] {
  const backend = useBackend();
  const q = useQuery({ queryKey: ["proposals"], queryFn: backend.proposals, refetchInterval: 15_000 });
  return q.data ?? [];
}

export function useReview() {
  const backend = useBackend();
  const qc = useQueryClient();
  const { flash } = useStudio();
  const done = () => {
    qc.invalidateQueries({ queryKey: ["proposals"] });
    qc.invalidateQueries({ queryKey: ["decks"] });
    qc.invalidateQueries({ queryKey: ["playlists"] });
  };
  const keep = useMutation({
    mutationFn: (id: string) => backend.keepProposal(id),
    onSuccess: () => {
      done();
      flash("Kept: written to the deck file.");
    },
    onError: (e) => flash(`Could not keep it: ${errorText(e)}`),
  });
  const revert = useMutation({
    mutationFn: (id: string) => backend.revertProposal(id),
    onSuccess: () => {
      done();
      flash("Reverted: nothing was written.");
    },
    onError: (e) => flash(errorText(e)),
  });
  return { keep: (id: string) => keep.mutate(id), revert: (id: string) => revert.mutate(id), busy: keep.isPending || revert.isPending };
}
