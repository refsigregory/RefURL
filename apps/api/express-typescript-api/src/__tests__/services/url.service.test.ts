import { UniqueConstraintError } from 'sequelize';
import { UrlService } from '../../services/url.service';
import Url from '../../models/url.model';
import { ConflictError, NotFoundError } from '../../types/errors';

jest.mock('../../models/url.model', () => ({
  __esModule: true,
  default: {
    create: jest.fn(),
    findAll: jest.fn(),
    findOne: jest.fn(),
    update: jest.fn(),
    destroy: jest.fn(),
    count: jest.fn(),
    sequelize: { literal: (sql: string) => sql },
  },
}));
jest.mock('nanoid', () => ({
  customAlphabet: () => () => 'abc123',
}));
jest.mock('../../utils/logger', () => ({
  info: jest.fn(),
  error: jest.fn(),
  warn: jest.fn(),
  debug: jest.fn(),
}));

const mocked = Url as unknown as Record<string, jest.Mock>;

const row = {
  id: 1,
  original_url: 'https://example.com',
  short_code: 'abc123',
  title: 'Test URL',
  clicks: 0,
  created_at: new Date(),
  clicks_at: new Date(),
  owner: 123,
};

const instance = (plain: typeof row) => ({
  get: (key?: string | { plain: boolean }) =>
    typeof key === 'string' ? plain[key as keyof typeof row] : plain,
  update: jest.fn(),
});

const response = {
  id: row.id,
  original_url: row.original_url,
  short_code: row.short_code,
  title: row.title,
  clicks: row.clicks,
  created_at: row.created_at,
  clicks_at: row.clicks_at,
};

describe('UrlService', () => {
  let urlService: UrlService;

  beforeEach(() => {
    jest.clearAllMocks();
    urlService = new UrlService();
  });

  describe('createUrl', () => {
    it('creates a URL with a generated short code', async () => {
      mocked.create.mockResolvedValue(instance(row));

      const result = await urlService.createUrl({
        original_url: row.original_url,
        title: row.title,
        owner_id: 123,
      });

      expect(mocked.create).toHaveBeenCalledWith({
        original_url: row.original_url,
        short_code: 'abc123',
        title: row.title,
        owner: 123,
      });
      expect(result).toEqual(response);
    });

    it('honours a requested short code', async () => {
      mocked.create.mockResolvedValue(
        instance({ ...row, short_code: 'custom1' })
      );

      const result = await urlService.createUrl({
        original_url: row.original_url,
        short_code: 'custom1',
      });

      expect(mocked.create).toHaveBeenCalledWith(
        expect.objectContaining({ short_code: 'custom1', owner: null })
      );
      expect(result.short_code).toBe('custom1');
    });

    it('throws ConflictError when a requested code is taken', async () => {
      mocked.create.mockRejectedValue(new UniqueConstraintError({}));

      await expect(
        urlService.createUrl({
          original_url: row.original_url,
          short_code: 'taken',
        })
      ).rejects.toThrow(ConflictError);
      expect(mocked.create).toHaveBeenCalledTimes(1);
    });

    it('retries a generated code that collides', async () => {
      mocked.create
        .mockRejectedValueOnce(new UniqueConstraintError({}))
        .mockResolvedValueOnce(instance(row));

      await urlService.createUrl({ original_url: row.original_url });

      expect(mocked.create).toHaveBeenCalledTimes(2);
    });

    it('returns ids and counters as numbers', async () => {
      mocked.create.mockResolvedValue(
        instance({ ...row, id: '7', clicks: '3' } as unknown as typeof row)
      );

      const result = await urlService.createUrl({
        original_url: row.original_url,
      });

      expect(result.id).toBe(7);
      expect(result.clicks).toBe(3);
    });
  });

  describe('getUrlById', () => {
    it("only looks in the owner's links", async () => {
      mocked.findOne.mockResolvedValue(row);

      await urlService.getUrlById(1, 123);

      expect(mocked.findOne).toHaveBeenCalledWith({
        where: { id: 1, owner: 123 },
        raw: true,
      });
    });

    it("throws NotFoundError for someone else's link", async () => {
      mocked.findOne.mockResolvedValue(null);

      await expect(urlService.getUrlById(1, 999)).rejects.toThrow(
        NotFoundError
      );
    });
  });

  describe('resolveShortCode', () => {
    it('counts the click and returns the link', async () => {
      mocked.update.mockResolvedValue([1, [instance({ ...row, clicks: 1 })]]);

      const result = await urlService.resolveShortCode('abc123');

      expect(result.clicks).toBe(1);
      expect(mocked.update).toHaveBeenCalledWith(
        expect.objectContaining({ clicks: 'clicks + 1' }),
        { where: { short_code: 'abc123' }, returning: true }
      );
    });

    it('throws NotFoundError for an unknown code', async () => {
      mocked.update.mockResolvedValue([0, []]);

      await expect(urlService.resolveShortCode('nope')).rejects.toThrow(
        NotFoundError
      );
    });

    it('refuses to redirect to a stored unsafe URL', async () => {
      mocked.update.mockResolvedValue([
        1,
        [instance({ ...row, original_url: 'javascript:alert(1)' })],
      ]);

      await expect(urlService.resolveShortCode('abc123')).rejects.toThrow(
        NotFoundError
      );
    });
  });

  describe('updateUrl', () => {
    it("throws NotFoundError when the link is not the caller's", async () => {
      mocked.findOne.mockResolvedValue(null);

      await expect(
        urlService.updateUrl(1, 999, { title: 'x' })
      ).rejects.toThrow(NotFoundError);
    });

    it('throws ConflictError when the new short code is taken', async () => {
      mocked.findOne.mockResolvedValue(instance(row));
      mocked.count.mockResolvedValue(1);

      await expect(
        urlService.updateUrl(1, 123, { short_code: 'taken' })
      ).rejects.toThrow(ConflictError);
    });
  });

  describe('deleteUrl', () => {
    it("deletes the owner's link", async () => {
      mocked.destroy.mockResolvedValue(1);

      await urlService.deleteUrl(1, 123);

      expect(mocked.destroy).toHaveBeenCalledWith({
        where: { id: 1, owner: 123 },
      });
    });

    it('throws NotFoundError when nothing was deleted', async () => {
      mocked.destroy.mockResolvedValue(0);

      await expect(urlService.deleteUrl(1, 123)).rejects.toThrow(NotFoundError);
    });
  });
});
