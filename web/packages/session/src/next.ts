import "server-only";
import { cookies } from "next/headers";
import { apiRequest, checkSettings, type ApiCallOptions, type ApiResult, type ApiSettings } from "./api";

let settings: ApiSettings | undefined;

/**
 * The settings from the environment, checked once: HALITE_API_URL (the Rust app on this machine),
 * HALITE_FRONTEND_SECRET (shared with the Rust app) and HALITE_SESSION_COOKIE (its cookie's name).
 */
export function apiSettings(): ApiSettings {
  settings ??= checkSettings({
    baseUrl: process.env.HALITE_API_URL ?? "",
    secret: process.env.HALITE_FRONTEND_SECRET ?? "",
    cookieName: process.env.HALITE_SESSION_COOKIE ?? "",
  });
  return settings;
}

/**
 * Calls the app's API as the person making this request (Server Components and Server Functions
 * only). Reading the cookie makes the calling component dynamic, so it belongs inside a
 * `<Suspense>` hole, never in the static shell. `timeoutMs` shortens (or lengthens) this call's
 * limit; the default is `API_TIMEOUT_MS`, 20 s.
 */
export async function api<T>(
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE",
  path: string,
  options: ApiCallOptions = {},
): Promise<ApiResult<T>> {
  // Cookies first: during a build's prerender this is where Next.js stops and marks the
  // component dynamic. Checking the settings first would throw there instead, since a build
  // has no API address.
  const jar = await cookies();
  const s = apiSettings();
  return apiRequest<T>(s, jar.get(s.cookieName)?.value, method, path, options);
}
