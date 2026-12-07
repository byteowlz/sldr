import { useContext, type Context } from "react";

/** Read a context that must have a provider; fail loudly when it has none. */
export function useRequiredContext<T>(ctx: Context<T | null>, hook: string, provider: string): T {
  const value = useContext(ctx);
  if (!value) throw new Error(`${hook} outside <${provider}>`);
  return value;
}
