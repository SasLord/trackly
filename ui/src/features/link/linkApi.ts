// Раздел «Link» (фаза 44, план 18): типизированные обёртки над админ-командами Link.
// Идут через apiCall (Tauri invoke или HTTP) — bindings.ts в рантайме не импортируется,
// только типы.
import { apiCall } from '@trackly/transport/client';
import type {
  BannedDeviceDto,
  CreateInviteRequest,
  InviteIssuedDto,
  InviteRowDto,
  LinkBuildDto,
  LinkDeviceRowDto,
  LinkLoginRowDto,
  LinkTestMemberDto,
  DeleteDevicesResultDto,
  RevokeResultDto,
  UpdateLaggingResultDto,
  UpdateNowResultDto,
  UserLinkStatusDto,
} from '../../bindings';

export const linkApi = {
  invitesCreate: (req: CreateInviteRequest) =>
    apiCall<InviteIssuedDto>('link_invites_create', { req }),
  invitesList: () => apiCall<InviteRowDto[]>('link_invites_list', {}),
  invitesRevoke: (id: number) => apiCall<null>('link_invites_revoke', { id }),
  loginsList: () => apiCall<LinkLoginRowDto[]>('link_logins_list', {}),
  loginsRevoke: (loginId: number) => apiCall<null>('link_logins_revoke', { loginId }),
  devicesList: () => apiCall<BannedDeviceDto[]>('link_devices_list', {}),
  devicesAll: () => apiCall<LinkDeviceRowDto[]>('link_devices_all', {}),
  devicesBan: (deviceId: string) => apiCall<null>('link_devices_ban', { deviceId }),
  devicesAllow: (deviceId: string) => apiCall<null>('link_devices_allow', { deviceId }),
  userStatus: (userId: number) => apiCall<UserLinkStatusDto>('users_link_status', { userId }),
  // Фаза 45-15: сборки, тестовый канал, закрепление (D-16, D-24).
  buildsList: () => apiCall<LinkBuildDto[]>('link_builds_list', {}),
  buildsAssign: (channel: 'stable' | 'test', buildId: number | null) =>
    apiCall<null>('link_builds_assign', { channel, buildId }),
  buildsDelete: (buildId: number) => apiCall<null>('link_builds_delete', { buildId }),
  testMembers: () => apiCall<LinkTestMemberDto[]>('link_builds_test_members', {}),
  memberAdd: (kind: 'device' | 'user', subjectId: string) =>
    apiCall<null>('link_builds_member_add', { kind, subjectId }),
  memberRemove: (kind: 'device' | 'user', subjectId: string) =>
    apiCall<null>('link_builds_member_remove', { kind, subjectId }),
  devicePin: (deviceId: string, pinned: boolean) =>
    apiCall<null>('link_builds_device_pin', { deviceId, pinned }),
  // Фаза 45.1-11: действия над компьютерами.
  devicesUpdateNow: (deviceId: string) =>
    apiCall<UpdateNowResultDto>('link_devices_update_now', { deviceId }),
  devicesUpdateLagging: (deviceIds: string[]) =>
    apiCall<UpdateLaggingResultDto>('link_devices_update_lagging', { deviceIds }),
  devicesHide: (deviceId: string) => apiCall<null>('link_devices_hide', { deviceId }),
  devicesShow: (deviceId: string) => apiCall<null>('link_devices_show', { deviceId }),
  devicesDelete: (deviceIds: string[]) =>
    apiCall<DeleteDevicesResultDto>('link_devices_delete', { deviceIds }),
  userRevoke: (userId: number) => apiCall<RevokeResultDto>('users_revoke_link', { userId }),
};
