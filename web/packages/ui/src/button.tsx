"use client";

import { useId, type ReactNode } from "react";
import { Button as AriaButton, type ButtonProps as AriaButtonProps } from "react-aria-components";
import styles from "./button.module.css";
import { cx } from "./cx";

export type ButtonProps = Omit<AriaButtonProps, "children" | "className" | "style" | "isPending" | "isDisabled"> & {
  /**
   * primary: the one action the view exists for (at most one per view); secondary: the other
   * reasonable choices; quiet: repeated or low-weight actions; danger: only the final button of a
   * confirmation that destroys or cuts off (pattern 1).
   */
  variant?: "primary" | "secondary" | "quiet" | "danger";
  size?: "default" | "compact";
  /** The verb and object: "Deploy v1.5.0". */
  children: ReactNode;
  /**
   * While the request is in flight: the -ing label ("Deploying v1.5.0…"). The button is inert, so
   * there's no double submit, and screen readers hear the new label.
   */
  pendingLabel?: string;
  pending?: boolean;
  /** Why the action is off, shown next to the button and linked to it ("Needs a connection."). */
  disabledReason?: string;
  /**
   * When the reason is shown on its own line elsewhere (as `ConfirmDialog` does, above its
   * buttons): that element's id. The button is described by it and doesn't repeat the reason.
   */
  disabledReasonId?: string;
  icon?: ReactNode;
  className?: string;
};

export function Button({
  variant = "secondary",
  size = "default",
  children,
  pendingLabel,
  pending = false,
  disabledReason,
  disabledReasonId,
  icon,
  className,
  ...rest
}: ButtonProps) {
  const ownReasonId = useId();
  const reasonId = disabledReasonId ?? ownReasonId;
  const button = (
    <AriaButton
      {...rest}
      isPending={pending}
      isDisabled={Boolean(disabledReason)}
      {...(disabledReason ? { "aria-describedby": reasonId } : {})}
      className={cx(styles.button, styles[variant], size === "compact" && styles.compact, className)}
    >
      {pending ? <span className={styles.spinner} aria-hidden="true" /> : icon}
      <span>{pending && pendingLabel ? pendingLabel : children}</span>
    </AriaButton>
  );
  if (!disabledReason || disabledReasonId) return button;
  return (
    <span className={styles.withReason}>
      {button}
      <span id={reasonId} className={styles.reason}>
        {disabledReason}
      </span>
    </span>
  );
}
