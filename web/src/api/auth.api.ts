import { req, setToken } from "./client";

export interface TokenResponse {
  token: string;
  token_type: string;
  expires_in: number;
}

export interface OtpVerifyResponse {
  token?: TokenResponse;
  needs_role: boolean;
}

export async function sendOtp(email: string): Promise<void> {
  await req<unknown>("/auth/otp/send", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email }),
  });
}

export async function verifyOtp(email: string, code: string): Promise<OtpVerifyResponse> {
  const data = await req<OtpVerifyResponse>("/auth/otp/verify", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, code }),
  });
  if (data.token) setToken(data.token.token);
  return data;
}

export async function completeRegistration(email: string, role: string): Promise<TokenResponse> {
  const data = await req<TokenResponse>("/auth/otp/register", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, role }),
  });
  setToken(data.token);
  return data;
}
