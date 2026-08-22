import { req, authHeaders } from "./client";

export interface UserVehicleResponse {
  id: string;
  plate: string;
  vehicle_class: string;
  fuel: string;
  transmission: string;
  is_default: boolean;
}

export interface CreateVehicleBody {
  plate: string;
  vehicle_class: string;
  fuel?: string;
  transmission?: string;
}

export async function fetchMyVehicles(): Promise<UserVehicleResponse[]> {
  return req<UserVehicleResponse[]>("/vehicles/mine", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function createVehicle(body: CreateVehicleBody): Promise<UserVehicleResponse> {
  return req<UserVehicleResponse>("/vehicles", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}
