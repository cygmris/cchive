/**
 * CodexDaemonBanner — shown when the Codex background daemon started before
 * cchive last changed a gateway.
 *
 * The daemon only knows the gateways it loaded at startup. Until it is
 * restarted, a session created on the new gateway cannot be resumed once the
 * gateway is no longer the active one (Codex reports the provider as "no
 * longer configured"). Restarting interrupts running Codex sessions, so cchive
 * never does it on its own: the button asks first.
 */
import { Button } from "@/ui/Button";
import { Warning } from "@/ui/icons";
import { useToast } from "@/ui/Toast";
import { useCodexDaemonStatus, useRestartCodexDaemon } from "@/lib/queries";

export function CodexDaemonBanner() {
  const { toast } = useToast();
  const { data } = useCodexDaemonStatus();
  const restart = useRestartCodexDaemon();

  if (!data?.needsRestart) return null;

  function onRestart() {
    if (
      !window.confirm(
        "Restart the Codex daemon? Codex sessions that are running right now will be interrupted.",
      )
    )
      return;
    restart.mutate(undefined, {
      onSuccess: () =>
        toast({ title: "Codex daemon restarted", variant: "success" }),
      onError: (error) =>
        toast({
          title: "Couldn't restart the Codex daemon",
          description: error.message,
          variant: "danger",
        }),
    });
  }

  return (
    <div
      role="alert"
      style={{
        display: "flex",
        alignItems: "center",
        gap: "var(--space-2_5)",
        padding: "12px 14px",
        marginBottom: "var(--space-2)",
        background: "color-mix(in srgb, var(--warning) 14%, transparent)",
        border: "1px solid color-mix(in srgb, var(--warning) 32%, transparent)",
        borderRadius: "var(--radius-xl)",
      }}
    >
      <Warning
        size={17}
        aria-hidden
        style={{ color: "var(--warning)", flexShrink: 0 }}
      />
      <div
        style={{
          flex: 1,
          minWidth: 0,
          fontFamily: "var(--font-sans)",
          fontSize: "var(--fs-body-sm)",
          lineHeight: "var(--lh-body-sm)",
          color: "var(--text-2)",
        }}
      >
        <span style={{ fontWeight: "var(--weight-semibold)", color: "var(--text)" }}>
          Codex needs a restart to know this gateway.
        </span>{" "}
        Until then, sessions started on it can't be resumed after you switch to
        an account or another gateway.
      </div>
      <Button size="sm" disabled={restart.isPending} onClick={onRestart}>
        {restart.isPending ? "Restarting…" : "Restart Codex daemon"}
      </Button>
    </div>
  );
}
