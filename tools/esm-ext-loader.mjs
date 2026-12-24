/**
 * Resolve hook that lets Node load the tsc output of `js/dist`.
 *
 * `js/tsconfig.json` uses `moduleResolution: "bundler"`, so emitted ESM keeps
 * extensionless relative imports (`from '../sdk/scene'`). Bundlers rewrite
 * those; plain `node` does not, so we append `.js` on a second attempt.
 *
 * Registered by tools/build-boxscene-demos.mjs via `node:module`'s `register()`.
 */

export async function resolve(specifier, context, nextResolve) {
  try {
    return await nextResolve(specifier, context);
  } catch (error) {
    const isRelative = /^\.{1,2}\//.test(specifier);
    const hasExtension = /\.[cm]?[jt]s$/.test(specifier);
    if (isRelative && !hasExtension) {
      return nextResolve(`${specifier}.js`, context);
    }
    throw error;
  }
}