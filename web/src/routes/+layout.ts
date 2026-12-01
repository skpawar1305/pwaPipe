// Pure client-side app: nothing is rendered on a server, and every route is
// static so the whole shell can be cached for offline use.
export const ssr = false;
export const prerender = true;
export const trailingSlash = "never";
