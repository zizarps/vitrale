/** Fills a page. What it returns runs when the page is left. */
export type Page = (main: HTMLElement) => (() => void) | void;
