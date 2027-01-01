// Fret Food, a chord game by cracklydisc with a licence of its own (fretfood/CHANGES.md). It's a page in a frame, there
// only while it's shown, so its keys, styles and drawing stay out of this one's way.

export class FretFood {
  /** `host`: { listen(shapes or null), input(), fullScreen() }. */
  constructor(place, host) {
    this.place = place;
    this.strums = 0; // heard since it was opened
    window.fretFoodHost = host;
  }

  get game() {
    return this.place.firstChild?.contentWindow?.fretFood;
  }

  open() {
    this.strums = 0;
    const frame = document.createElement("iframe");
    frame.title = "Fret Food";
    frame.src = "fretfood/index.html";
    // (its keys; not after another preset, picked with the View menu open)
    let first = true;
    frame.addEventListener("load", () => {
      if (first || document.activeElement === frame) frame.contentWindow.focus();
      first = false;
    });
    this.place.replaceChildren(frame);
  }

  /** What was played so far is kept. */
  close() {
    if (!this.place.firstChild) return;
    this.game?.stop();
    window.fretFoodHost.listen(null);
    this.place.replaceChildren();
  }

  /** Another preset: the kitchen is painted again, unless a round is on (the next one has it). */
  recolour() {
    if (this.place.firstChild && !this.game?.busy()) this.place.firstChild.contentWindow.location.reload();
  }

  hear(strum) {
    this.strums++;
    this.game?.hear(strum);
  }
}
