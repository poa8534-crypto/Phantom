// Small rules for the Inspect drawer.

/** A link found on a page as a full web address, or null when it is not one to open. */
export function absolute(link: string, page: string): string | null {
  try {
    const url = new URL(link, page);
    return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : null;
  } catch {
    return null;
  }
}

/** Whether two addresses are the same page, ignoring the `#part`. */
export function samePage(a: string, b: string): boolean {
  const bare = (u: string) => {
    try {
      const url = new URL(u);
      url.hash = '';
      return url.href;
    } catch {
      return u;
    }
  };
  return bare(a) === bare(b);
}
