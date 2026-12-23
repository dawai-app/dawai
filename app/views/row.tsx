// A row of an open track, and what stands in for a part that failed.
import { Component, type ReactNode } from "react";
import { Button } from "../look/index.ts";

/** What's beside it on the left, and what's drawn along the song. */
export const LaneRow = ({ name, head, children }: { name: string; head?: ReactNode; children: ReactNode }) => (
  <div className="pair-row"><div>{head ?? <h3>{name}</h3>}</div><Guard name={name}>{children}</Guard></div>
);

/** If what's in it fails, it says so and the rest carries on. `small`: among buttons. */
export class Guard extends Component<{ name: string; small?: boolean; children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  override render() {
    const { name, small, children } = this.props;
    if (!this.state.failed) return children;
    const again = <Button small label={`Try again: ${name}`} onPress={() => this.setState({ failed: false })}>Try again</Button>;
    return small ? <span className="broken" role="status">{name} failed {again}</span> : <div className="lane"><p className="broken inside" role="status">{name} couldn’t be shown. {again}</p></div>;
  }
}
