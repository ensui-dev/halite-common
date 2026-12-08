"use client";

import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Dialog, Heading, Modal, ModalOverlay } from "react-aria-components";
import { Button } from "./button";
import styles from "./confirm-dialog.module.css";
import { cx } from "./cx";

export type ConfirmDialogProps = {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  /** The action as a question with its target: "Roll back vclubroom-prod from v1.4.2 to v1.4.1?" */
  title: string;
  /** One to three sentences: what changes, what stays, how to undo. */
  children: ReactNode;
  /** The confirm button, named exactly like the title's verb: "Roll back to v1.4.1". */
  confirmLabel: string;
  /** Its -ing form while sending: "Rolling back…". */
  pendingLabel: string;
  /** danger only when the action destroys or cuts off (D14 rule 2). */
  variant?: "primary" | "danger";
  /** A required checkbox, for the major-version acknowledgement. */
  acknowledgement?: string;
  /** Told when the acknowledgement is ticked or cleared. */
  onAcknowledge?: (acknowledged: boolean) => void;
  /** Highlights the acknowledgement (the server answered `major_confirmation_required`). */
  acknowledgementNeeded?: boolean;
  /**
   * "Confirm it's you", when the server asks (`reauthentication_required`), inline. When it
   * appears in an open dialog, focus moves to its first field.
   */
  reauth?: ReactNode;
  /** The server's sentence when it refused, with a way forward (pattern 4). */
  error?: ReactNode;
  pending?: boolean;
  /**
   * Why the confirm button is off, in the app's words, when the app knows it can't go ahead:
   * "vclubroom-prod is busy with job 61." Shown above the buttons and linked to the button
   * (pattern 3). Comes before the acknowledgement's own reason.
   */
  disabledReason?: string;
  onConfirm: () => void;
};

const FIELDS = 'input:not([type="hidden"]):not([disabled]), select:not([disabled]), textarea:not([disabled])';

/** Why the confirm button is off, if it is: the app's reason first, then the unticked box. */
export function confirmOffReason(disabledReason: string | undefined, unticked: boolean): string | undefined {
  return disabledReason || (unticked ? "Tick the box above first." : undefined);
}

/** Runs once when it mounts: focus moves to what `target` finds. */
function FocusOnMount({ target }: { target: () => HTMLElement | null | undefined }) {
  // Mount only: the target is read when the dialog (or the reauth slot) appears.
  useEffect(() => target()?.focus(), []);
  return null;
}

/**
 * Pattern 2: asks once, in words that say what will happen, to what, and whether it can be
 * undone. Never a browser dialog. Escape and Cancel close it (not while sending) and focus goes
 * back to the button that opened it; Enter confirms only from the confirm button, so nothing
 * happens on a stray key press.
 *
 * On open, a danger confirmation focuses its question, so it's read before anything can be
 * pressed (`alertdialog`); the others (`dialog`) focus their first field, or the confirm button
 * when there's none.
 */
export function ConfirmDialog({
  isOpen,
  onOpenChange,
  title,
  children,
  confirmLabel,
  pendingLabel,
  variant = "primary",
  acknowledgement,
  acknowledgementNeeded = false,
  onAcknowledge,
  reauth,
  error,
  pending = false,
  disabledReason,
  onConfirm,
}: ConfirmDialogProps) {
  const [acknowledged, setAcknowledged] = useState(false);
  const ackId = useId();
  const reasonId = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const dialogRef = useRef<HTMLElement>(null);
  const buttonsRef = useRef<HTMLDivElement>(null);
  const reauthRef = useRef<HTMLDivElement>(null);
  const danger = variant === "danger";
  const reason = confirmOffReason(disabledReason, acknowledgement !== undefined && !acknowledged);
  const close = (open: boolean) => {
    if (!open) {
      setAcknowledged(false);
      onAcknowledge?.(false);
    }
    onOpenChange(open);
  };
  const initialFocus = () =>
    danger
      ? headingRef.current
      : (dialogRef.current?.querySelector<HTMLElement>(FIELDS) ?? buttonsRef.current?.querySelector<HTMLElement>("button:last-child:not([disabled])"));
  return (
    <ModalOverlay className={cx(styles.scrim)} isOpen={isOpen} onOpenChange={close} isDismissable={!pending} isKeyboardDismissDisabled={pending}>
      <Modal className={cx(styles.modal)}>
        <Dialog ref={dialogRef} className={cx(styles.dialog)} role={danger ? "alertdialog" : "dialog"}>
          <Heading ref={headingRef} slot="title" tabIndex={-1} className={cx(styles.title, "title-section")}>
            {title}
          </Heading>
          <div className={cx(styles.body, "body")}>{children}</div>
          {acknowledgement ? (
            <label className={cx(styles.ack, acknowledgementNeeded && !acknowledged && styles.needed, "body")} htmlFor={ackId}>
              <input id={ackId} type="checkbox" checked={acknowledged} onChange={(e) => {
                  setAcknowledged(e.target.checked);
                  onAcknowledge?.(e.target.checked);
                }} disabled={pending} />
              <span>{acknowledgement}</span>
            </label>
          ) : null}
          {reauth ? (
            <div ref={reauthRef} className={styles.reauth}>
              {reauth}
              <FocusOnMount target={() => reauthRef.current?.querySelector<HTMLElement>(FIELDS)} />
            </div>
          ) : null}
          {error ? (
            <p className={cx(styles.error, "detail")} role="alert">
              {error}
            </p>
          ) : null}
          {reason ? (
            <p id={reasonId} className={cx(styles.reason, "detail")}>
              {reason}
            </p>
          ) : null}
          <div ref={buttonsRef} className={styles.buttons}>
            <Button variant="secondary" onPress={() => !pending && close(false)}>
              Cancel
            </Button>
            <Button
              variant={variant}
              pending={pending}
              pendingLabel={pendingLabel}
              onPress={onConfirm}
              {...(reason ? { disabledReason: reason, disabledReasonId: reasonId } : {})}
            >
              {confirmLabel}
            </Button>
          </div>
          {/* Last, so its effect runs after the reauth slot's: on open, this one decides. */}
          <FocusOnMount target={initialFocus} />
        </Dialog>
      </Modal>
    </ModalOverlay>
  );
}
