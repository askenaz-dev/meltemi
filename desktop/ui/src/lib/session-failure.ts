// SPDX-License-Identifier: Apache-2.0
// Older daemons store ACP error data inside a rendered error. Match stable
// refusal kinds first. Never interpolate provider JSON into a translated hint.
export function sessionFailure(detail: string) {
  if (/provider_cli_not_launchable|agent_not_found|executable not found/i.test(detail)) return "work.launch";
  if (/provider_surface_not_signed_in|not logged in|authentication required|\/login\b|unauthorized/i.test(detail)) return "work.login";
  if (/model_not_found|model is not supported|provider_option_incompatible|unknown option|invalid (?:value|effort|model)/i.test(detail)) return "work.optionError";
  if (/provider_version_unreadable|provider_version_mismatch/i.test(detail)) return "work.version";
  if (/provider_handshake_failed|provider_refused_session|provider_thread_refused/i.test(detail)) return "work.handshake";
  if (/provider_gone|provider_turn_failed/i.test(detail)) return "work.turnFailed";
  if (/forge_profile|forge_installation/i.test(detail)) return "work.forgeError";
  if (/acp session failed|provider_/i.test(detail)) return "work.error";
  return null;
}
