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
    ...init,
    headers: { "Content-Type": "application/json", ...init?.headers },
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

// ─── GitHub ───────────────────────────────────────────────────────────────────

export interface GithubConnection {
  github_username: string;
  scopes: string[];
  connected_at: string;
}

export interface GithubStatusResponse {
  connected: false;
  connection?: undefined;
}

export interface GithubStatusConnected {
  connected: true;
  connection: GithubConnection;
}

function bearer(token: string): HeadersInit {
  return { Authorization: `Bearer ${token}` };
}

// ─── Reports ─────────────────────────────────────────────────────────────────

export interface ReportSummary {
  id: string;
  title: string;
  period_start: string;
  period_end: string;
  status: "pending" | "generating" | "completed" | "failed";
  generated_at: string | null;
  created_at: string;
}

export interface Report extends ReportSummary {
  content_md: string | null;
  error_message: string | null;
  custom_instructions: string | null;
}

export const reports = {
  list: (token: string) =>
    request<{ reports: ReportSummary[] }>("/reports", {
      headers: { Authorization: `Bearer ${token}` },
    }),

  get: (token: string, id: string) =>
    request<Report>(`/reports/${id}`, {
      headers: { Authorization: `Bearer ${token}` },
    }),

  create: (
    token: string,
    body: {
      period_start: string;
      period_end: string;
      custom_instructions?: string | null;
      org_ids?: string[];
    }
  ) =>
    request<Report>("/reports", {
      method: "POST",
      headers: { Authorization: `Bearer ${token}` },
      body: JSON.stringify(body),
    }),

  rename: (token: string, id: string, title: string) =>
    request<void>(`/reports/${id}`, {
      method: "PATCH",
      headers: { Authorization: `Bearer ${token}` },
      body: JSON.stringify({ title }),
    }),

  delete: (token: string, id: string) =>
    request<void>(`/reports/${id}`, {
      method: "DELETE",
      headers: { Authorization: `Bearer ${token}` },
    }),

  getOrgs: (token: string, id: string) =>
    request<{ org_ids: string[] }>(`/reports/${id}/orgs`, {
      headers: { Authorization: `Bearer ${token}` },
    }),

  updateOrgs: (token: string, id: string, org_ids: string[]) =>
    request<void>(`/reports/${id}/orgs`, {
      method: "PUT",
      headers: { Authorization: `Bearer ${token}` },
      body: JSON.stringify({ org_ids }),
    }),

  share: (token: string, id: string) =>
    request<{ url: string; token: string }>(`/reports/${id}/share`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}` },
    }),

  exportPdf: (token: string, id: string) =>
    request<PdfExport>(`/reports/${id}/export/pdf`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}` },
    }),

  getExport: (token: string, id: string) =>
    request<PdfExport>(`/reports/${id}/export/pdf`, {
      headers: { Authorization: `Bearer ${token}` },
    }),
};

export interface PdfExport {
  id: string;
  status: "pending" | "completed" | "failed";
  download_url: string | null;
  error_message?: string | null;
  created_at: string;
}

// ─── Orgs ─────────────────────────────────────────────────────────────────────

export interface Org {
  id: string;
  name: string;
  slug: string;
  created_at: string;
}

export interface OrgMember {
  user_id: string;
  email: string;
  display_name: string;
  avatar_url: string | null;
  role: "admin" | "member";
  joined_at: string;
}

export interface OrgDetail {
  org: Org;
  members: OrgMember[];
  caller_role: "admin" | "member";
}

export interface OrgReportSummary {
  id: string;
  title: string;
  period_start: string;
  period_end: string;
  status: "pending" | "generating" | "completed" | "failed";
  generated_at: string | null;
  created_at: string;
  author_name: string;
}

export const orgs = {
  create: (token: string, body: { name: string }) =>
    request<Org>("/orgs", {
      method: "POST",
      headers: bearer(token),
      body: JSON.stringify(body),
    }),

  list: (token: string) =>
    request<{ orgs: Org[] }>("/orgs", { headers: bearer(token) }),

  get: (token: string, slug: string) =>
    request<OrgDetail>(`/orgs/${slug}`, { headers: bearer(token) }),

  invite: (token: string, slug: string, email: string) =>
    request<void>(`/orgs/${slug}/invites`, {
      method: "POST",
      headers: bearer(token),
      body: JSON.stringify({ email }),
    }),

  acceptInvite: (token: string, inviteToken: string) =>
    request<Org>(`/orgs/invites/${inviteToken}/accept`, {
      method: "POST",
      headers: bearer(token),
    }),

  listReports: (token: string, slug: string) =>
    request<{ reports: OrgReportSummary[] }>(`/orgs/${slug}/reports`, {
      headers: bearer(token),
    }),
};

export const shareApi = {
  get: (token: string) => request<Report>(`/share/${token}`),
};

export const github = {
  status: (token: string) =>
    request<GithubStatusResponse | GithubStatusConnected>("/github/status", {
      headers: bearer(token),
    }),

  connectStart: (token: string) =>
    request<{ url: string }>("/github/connect/start", {
      method: "POST",
      headers: bearer(token),
    }),

};
