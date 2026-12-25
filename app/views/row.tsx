// A row that runs along the song, and what stands in for a part that failed.
import { Component, createRef, type ReactNode } from "react";
import { Blank, Button } from "../look/index.ts";

/** What's beside it on the left, and what's drawn along the song. */
export const LaneRow = ({ name, head, children }: { name: string; head?: ReactNode; children: ReactNode }) => (
  <div className="pair-row"><div className="row-head">{head ?? <h3>{name}</h3>}</div><Guard name={name}>{children}</Guard></div>
);

/** If what's in it fails, it says so and the rest carries on. `small`: among buttons. */
export class Guard extends Component<{ name: string; small?: boolean; children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  #tried = false;
  #at = createRef<HTMLDivElement>();
  static getDerivedStateFromError() { return { failed: true }; }
  // It failed again: the keyboard stays on the button.
  override componentDidUpdate() {
    if (!this.state.failed) return;
    if (this.#tried && document.activeElement === document.body) this.#at.current?.querySelector("button")?.focus();
    this.#tried = false;
  }
  override render() {
    const { name, small, children } = this.props, again = () => { this.#tried = true; this.setState({ failed: false }); };
    if (!this.state.failed) return children;
    if (small) return <div className="broken" ref={this.#at}><span>{name} failed</span><Button small label={`Try again: ${name}`} onPress={again}>Try again</Button></div>;
    return <div className="lane" ref={this.#at}><Blank wide failed title={`${name} couldn’t be shown.`} action={{ name: "Try again", onPress: again }} /></div>;
  }
}
