const BASE = import.meta.env.VITE_API_URL ?? "/api";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string
  ) {
    super(message);
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    credentials: "include", // send HttpOnly cookies
    headers: { "Content-Type": "application/json", ...init?.headers },
    ...init,
  });

  if (!res.ok) {
    const body = await res.json().catch(() => ({ error: res.statusText }));
    throw new ApiError(res.status, body.error ?? res.statusText);
  }

  if (res.status === 204) return undefined as T;
  return res.json() as Promise<T>;
}

// ─── Auth ────────────────────────────────────────────────────────────────────

export interface User {
  id: string;
  email: string;
  display_name: string;
  avatar_url: string | null;
}

export interface AuthResponse {
  access_token: string;
  user: User;
}

export const auth = {
  register: (body: { email: string; password: string; display_name: string }) =>
    request<AuthResponse>("/auth/register", { method: "POST", body: JSON.stringify(body) }),

  login: (body: { email: string; password: string }) =>
    request<AuthResponse>("/auth/login", { method: "POST", body: JSON.stringify(body) }),

  logout: () => request<void>("/auth/logout", { method: "POST" }),

  refresh: () => request<AuthResponse>("/auth/refresh", { method: "POST" }),

  me: (token: string) =>
    request<{ user_id: string; email: string }>("/auth/me", {
      headers: { Authorization: `Bearer ${token}` },
    }),

  passwordResetRequest: (email: string) =>
    request<void>("/auth/password/request", {
      method: "POST",
      body: JSON.stringify({ email }),
    }),

  passwordResetConfirm: (body: { token: string; new_password: string }) =>
    request<void>("/auth/password/reset", {
      method: "POST",
      body: JSON.stringify(body),
    }),
};
