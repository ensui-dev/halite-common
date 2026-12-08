import { renderToString } from "react-dom/server";
import {
  Button as AriaButton,
  Cell,
  Checkbox,
  Column,
  ComboBox,
  Dialog,
  DialogTrigger,
  DropZone,
  FileTrigger,
  Input,
  Label,
  ListBox,
  ListBoxItem,
  Menu,
  MenuItem,
  MenuTrigger,
  Modal,
  Popover,
  ProgressBar,
  Row,
  Select,
  SelectValue,
  Switch,
  Table,
  TableBody,
  TableHeader,
  TextField,
  ToggleButton,
  ToggleButtonGroup,
} from "react-aria-components";
import { describe, expect, it } from "vitest";
import { Banner, Button, EmptyState, ErrorPanel, PageHeader, Skeleton, Status, STYLE_ATTRIBUTES, type StatusKind } from "./index";

const styleAttributes = (html: string) => [...html.matchAll(/style="([^"]*)"/g)].map((m) => m[1]);

describe("STYLE_ATTRIBUTES", () => {
  it("covers every style attribute React Aria renders on the server", () => {
    const html = renderToString(
      <div>
        <AriaButton>Go</AriaButton>
        <Checkbox>Agree</Checkbox>
        <Switch>On</Switch>
        <TextField>
          <Label>Name</Label>
          <Input />
        </TextField>
        <DialogTrigger>
          <AriaButton>Open</AriaButton>
          <Modal>
            <Dialog>hi</Dialog>
          </Modal>
        </DialogTrigger>
        <MenuTrigger>
          <AriaButton>More</AriaButton>
          <Popover>
            <Menu>
              <MenuItem>a</MenuItem>
            </Menu>
          </Popover>
        </MenuTrigger>
        <Table aria-label="t">
          <TableHeader>
            <Column isRowHeader>A</Column>
          </TableHeader>
          <TableBody>
            <Row>
              <Cell>1</Cell>
            </Row>
          </TableBody>
        </Table>
        <ToggleButtonGroup>
          <ToggleButton id="a">A</ToggleButton>
        </ToggleButtonGroup>
        <Select>
          <Label>S</Label>
          <AriaButton>
            <SelectValue />
          </AriaButton>
          <Popover>
            <ListBox>
              <ListBoxItem>x</ListBoxItem>
            </ListBox>
          </Popover>
        </Select>
        <ComboBox>
          <Label>C</Label>
          <Input />
          <Popover>
            <ListBox>
              <ListBoxItem>x</ListBoxItem>
            </ListBox>
          </Popover>
        </ComboBox>
        <DropZone>drop</DropZone>
        <FileTrigger>
          <AriaButton>f</AriaButton>
        </FileTrigger>
        <ProgressBar aria-label="p" value={30} />
      </div>,
    );
    const found = styleAttributes(html);
    expect(found.length).toBeGreaterThan(0);
    for (const value of found) expect(STYLE_ATTRIBUTES, value).toContain(value);
  });

  it("holds no style attributes in Halite's own components", () => {
    const html = renderToString(
      <div>
        <Button variant="primary">Deploy v1.5.0</Button>
        <Button disabledReason="Needs a connection.">Deploy v1.5.0</Button>
        <Banner tone="warning">The last backup is 3 days old.</Banner>
        <EmptyState title="No servers yet">Add one to deploy to it.</EmptyState>
        <ErrorPanel title="Couldn't reach Halite Deploy" onRetry={() => undefined} />
        <PageHeader title="vclubroom-prod" back={{ href: "/servers", label: "Servers" }} />
        <Skeleton rows={3} />
      </div>,
    );
    // React Aria's own hidden-element styles may appear; nothing else may.
    for (const value of styleAttributes(html)) expect(STYLE_ATTRIBUTES, value).toContain(value);
  });
});

describe("Button", () => {
  it("links the reason it's off", () => {
    const html = renderToString(<Button disabledReason="Needs a connection.">Deploy v1.5.0</Button>);
    const id = html.match(/aria-describedby="([^"]+)"/)?.[1];
    expect(id).toBeTruthy();
    expect(html).toContain(`id="${id}"`);
    expect(html).toContain("Needs a connection.");
    expect(html).toContain("disabled");
  });

  it("can leave its reason to a line shown elsewhere, still described by it", () => {
    const html = renderToString(
      <Button disabledReason="Tick the box above first." disabledReasonId="reason-1">
        Deploy v2.0.0
      </Button>,
    );
    expect(html).toContain('aria-describedby="reason-1"');
    expect(html).not.toContain("Tick the box above first.");
    expect(html).toContain("disabled");
  });

  it("shows the -ing label while pending", () => {
    const html = renderToString(
      <Button variant="primary" pending pendingLabel="Deploying v1.5.0…">
        Deploy v1.5.0
      </Button>,
    );
    expect(html).toContain("Deploying v1.5.0…");
    expect(html).not.toContain(">Deploy v1.5.0<");
  });
});

describe("Status", () => {
  it("always shows a word beside the glyph, and hides the glyph from screen readers", () => {
    const kinds: StatusKind[] = ["waiting", "running", "lost", "succeeded", "failed", "not-started", "offline", "online", "warning", "info"];
    for (const kind of kinds) {
      const html = renderToString(<Status kind={kind} word="Word" detail="Detail." />);
      expect(html, kind).toContain("Word");
      expect(html, kind).toContain('aria-hidden="true"');
    }
  });
});

describe("ConfirmDialog", () => {
  it("renders nothing while closed, so pages can hold it ready", async () => {
    const { ConfirmDialog } = await import("./index");
    const html = renderToString(
      <ConfirmDialog isOpen={false} onOpenChange={() => {}} title="Deploy v1.5.0 to shop?" confirmLabel="Deploy v1.5.0" pendingLabel="Deploying v1.5.0…" onConfirm={() => {}}>
        shop restarts with v1.5.0.
      </ConfirmDialog>,
    );
    expect(html).not.toContain("Deploy v1.5.0 to shop?");
  });

  it("turns its confirm button off with the app's reason first, then the unticked box", async () => {
    const { confirmOffReason } = await import("./confirm-dialog");
    expect(confirmOffReason("vclubroom-prod is busy with job 61.", true)).toBe("vclubroom-prod is busy with job 61.");
    expect(confirmOffReason(undefined, true)).toBe("Tick the box above first.");
    expect(confirmOffReason(undefined, false)).toBeUndefined();
    expect(confirmOffReason("", false)).toBeUndefined();
  });
});
