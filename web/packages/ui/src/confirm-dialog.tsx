"use client";

import { useId, useState, type ReactNode } from "react";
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
  /** "Confirm it's you", when the server asks (`reauthentication_required`), inline. */
  reauth?: ReactNode;
  /** The server's sentence when it refused, with a way forward (pattern 4). */
  error?: ReactNode;
  pending?: boolean;
  onConfirm: () => void;
};

/**
 * Pattern 2: asks once, in words that say what will happen, to what, and whether it can be
 * undone. Never a browser dialog. Escape and Cancel close it (not while sending); Enter confirms
 * only from the confirm button, so nothing happens on a stray key press.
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
  onConfirm,
}: ConfirmDialogProps) {
  const [acknowledged, setAcknowledged] = useState(false);
  const ackId = useId();
  const close = (open: boolean) => {
    if (!open) {
      setAcknowledged(false);
      onAcknowledge?.(false);
    }
    onOpenChange(open);
  };
  return (
    <ModalOverlay className={cx(styles.scrim)} isOpen={isOpen} onOpenChange={close} isDismissable={!pending} isKeyboardDismissDisabled={pending}>
      <Modal className={cx(styles.modal)}>
        <Dialog className={cx(styles.dialog)} role="alertdialog">
          <Heading slot="title" className={cx(styles.title, "title-section")}>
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
          {reauth ? <div className={styles.reauth}>{reauth}</div> : null}
          {error ? (
            <p className={cx(styles.error, "detail")} role="alert">
              {error}
            </p>
          ) : null}
          <div className={styles.buttons}>
            <Button variant="secondary" onPress={() => !pending && close(false)}>
              Cancel
            </Button>
            <Button
              variant={variant}
              pending={pending}
              pendingLabel={pendingLabel}
              onPress={onConfirm}
              {...(acknowledgement && !acknowledged ? { disabledReason: "Tick the box above first." } : {})}
            >
              {confirmLabel}
            </Button>
          </div>
        </Dialog>
      </Modal>
    </ModalOverlay>
  );
}
