"use client";

import { ListIcon, XIcon } from "@halite/icons";
import type { ReactNode } from "react";
import { Button, Dialog, DialogTrigger, Modal, ModalOverlay } from "react-aria-components";
import { cx } from "./cx";
import styles from "./frame.module.css";

/** Compact widths: a menu button in the top bar opens the navigation as a drawer (pattern 12). */
export function NavDrawer({ label, children }: { label: string; children: ReactNode }) {
  return (
    <DialogTrigger>
      <Button className={cx(styles.menuButton)} aria-label="Open navigation">
        <ListIcon size="nav" />
      </Button>
      <ModalOverlay className={cx(styles.scrim)} isDismissable>
        <Modal className={cx(styles.drawer)}>
          <Dialog className={cx(styles.drawerDialog)} aria-label={label}>
            {({ close }) => (
              <>
                <Button className={cx(styles.menuButton)} onPress={close} aria-label="Close navigation">
                  <XIcon size="nav" />
                </Button>
                {children}
              </>
            )}
          </Dialog>
        </Modal>
      </ModalOverlay>
    </DialogTrigger>
  );
}
