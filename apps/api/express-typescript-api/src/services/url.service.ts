import { customAlphabet } from 'nanoid';
import { Op, UniqueConstraintError } from 'sequelize';
import {
  UrlAttributes,
  UrlResponse,
  CreateUrlData,
  UpdateUrlData,
} from '../types/url.types';
import { ConflictError, NotFoundError } from '../types/errors';
import { isSafeRedirectUrl } from '../utils/url';
import logger from '../utils/logger';
import Url from '../models/url.model';

/** Generated codes avoid '-' and '_' so they read cleanly in a link. */
const generateShortCode = customAlphabet(
  'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789',
  6
);

/** Retries when a generated code collides with an existing one. */
const GENERATE_ATTEMPTS = 5;

export class UrlService {
  async createUrl(data: CreateUrlData): Promise<UrlResponse> {
    // A requested code is tried once: taken means taken. A generated one is
    // retried, because a collision is just bad luck.
    for (let attempt = 1; ; attempt++) {
      const short_code = data.short_code || generateShortCode();
      try {
        const url = await Url.create({
          original_url: data.original_url,
          short_code,
          title: data.title ?? null,
          owner: data.owner_id ?? null,
        } as UrlAttributes);
        return this.mapToResponse(url.get({ plain: true }));
      } catch (error) {
        if (!(error instanceof UniqueConstraintError)) {
          throw error;
        }
        if (data.short_code) {
          throw new ConflictError('This short code is already taken');
        }
        if (attempt >= GENERATE_ATTEMPTS) {
          throw new Error(
            `No free short code after ${GENERATE_ATTEMPTS} attempts`
          );
        }
      }
    }
  }

  async getUserUrls(owner_id: number): Promise<UrlResponse[]> {
    const urls = (await Url.findAll({
      where: { owner: owner_id },
      order: [
        ['created_at', 'DESC'],
        ['id', 'DESC'],
      ],
      raw: true,
    })) as UrlAttributes[];

    return urls.map((url) => this.mapToResponse(url));
  }

  /** One of the owner's links. Someone else's link is "not found", so ids cannot be probed. */
  async getUrlById(id: number, owner_id: number): Promise<UrlResponse> {
    const url = (await Url.findOne({
      where: { id, owner: owner_id },
      raw: true,
    })) as UrlAttributes | null;
    if (!url) {
      throw new NotFoundError('URL not found');
    }
    return this.mapToResponse(url);
  }

  /**
   * Counts a click and returns the link, in one statement so concurrent
   * clicks are all counted. Rows written by a seed or another backend have
   * not been through this service's rules, so the target is checked again.
   */
  async resolveShortCode(short_code: string): Promise<UrlResponse> {
    const [affected, rows] = await Url.update(
      {
        clicks: Url.sequelize!.literal('clicks + 1'),
        clicks_at: new Date(),
      } as never,
      { where: { short_code }, returning: true }
    );

    const url =
      affected > 0 ? (rows[0].get({ plain: true }) as UrlAttributes) : null;
    if (!url || !isSafeRedirectUrl(url.original_url)) {
      throw new NotFoundError('URL not found');
    }

    logger.debug(`Click recorded for ${short_code}`);
    return this.mapToResponse(url);
  }

  async updateUrl(
    id: number,
    owner_id: number,
    data: UpdateUrlData
  ): Promise<UrlResponse> {
    const url = await Url.findOne({ where: { id, owner: owner_id } });
    if (!url) {
      throw new NotFoundError('URL not found');
    }

    if (
      data.short_code !== undefined &&
      data.short_code !== url.get('short_code')
    ) {
      const taken = await Url.count({
        where: { short_code: data.short_code, id: { [Op.ne]: id } },
      });
      if (taken > 0) {
        throw new ConflictError('This short code is already taken');
      }
    }

    const changes: Partial<UrlAttributes> = {};
    if (data.original_url !== undefined)
      changes.original_url = data.original_url;
    if (data.title !== undefined) changes.title = data.title || null;
    if (data.short_code !== undefined) changes.short_code = data.short_code;

    try {
      await url.update(changes);
    } catch (error) {
      if (error instanceof UniqueConstraintError) {
        throw new ConflictError('This short code is already taken');
      }
      throw error;
    }
    return this.mapToResponse(url.get({ plain: true }));
  }

  async deleteUrl(id: number, owner_id: number): Promise<void> {
    const deleted = await Url.destroy({ where: { id, owner: owner_id } });
    if (deleted === 0) {
      throw new NotFoundError('URL not found');
    }
  }

  private mapToResponse(url: UrlAttributes): UrlResponse {
    return {
      id: Number(url.id),
      original_url: url.original_url,
      short_code: url.short_code,
      title: url.title ?? null,
      clicks: Number(url.clicks),
      created_at: url.created_at,
      clicks_at: url.clicks_at,
    };
  }
}

export const urlService = new UrlService();
