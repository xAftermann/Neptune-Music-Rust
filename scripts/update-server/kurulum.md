# Güncelleme sunucusu (VDS)

Güvenlik modeli: istemci, `latest.json` içindeki Ed25519 imzasını uygulamaya gömülü açık anahtarla doğrular.
Özel anahtar VDS'te hiç bulunmaz (bilgisayarında `%USERPROFILE%\.neptune-update\update-private.pem`).
VDS ele geçirilse bile saldırgan imzalı sürüm üretemez, istemciler sahte güncellemeyi reddeder.

## VDS kurulumu (bir kez)
1. Ayrı, yetkisiz bir kullanıcı: `adduser --disabled-password updates`
2. `mkdir -p /var/www/updates && chown updates:www-data /var/www/updates && chmod 750 /var/www/updates`
3. Yalnızca SSH anahtarı ile giriş (`PasswordAuthentication no`, `PermitRootLogin no`), güvenlik duvarında yalnız 22, 80, 443.
4. `nginx.conf` içindeki `ALANADI` yerine gerçek alan adını yaz, `certbot --nginx` ile sertifika al.
5. `updates` kullanıcısının `authorized_keys` satırına `restrict` ekle (yalnızca dosya kopyalama için kullanılır).

## Yayın
```
node scripts/update-publish.js "Neptune Music_11.0.0_x64-setup.exe" 11.0.0 --upload updates@89.47.113.108:/var/www/updates
```
